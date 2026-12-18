//! Deterministic simulated PROFIBUS DP-V0/DP-V1 master, GSD parser, FDL framing,
//! and non-blocking FerritePLC `ProcessImage` bridge.

pub mod bridge;
pub mod config;
pub mod error;
pub mod frame;
pub mod gsd;
pub mod master;

pub use bridge::{
    ProfibusBusService, ProfibusIoBridge, ProfibusTelemetrySnapshot,
    build_profibus_alarm_definitions,
};
pub use config::{
    IoSliceMapping, MAX_STATION_ADDRESS, MIN_DP_DIAG_LEN, ProfibusBaudRate, ProfibusMasterConfig,
    ProfibusSlaveConfig, RESERVED_UNADDRESSED_STATION, StationAddress,
};
pub use error::ProfibusError;
pub use frame::{
    ED, FC_REQUEST_DATA_EXCHANGE, FC_RESPONSE_DATA_EXCHANGE, FdlFrame, SAP_CHK_CFG, SAP_DPV1_MSAC1,
    SAP_SET_PRM, SAP_SLAVE_DIAG, SC, SD1, SD2, SD3, SD4, compute_fcs,
};
pub use gsd::{DEFAULT_FERRITE_RIO_GSD, GsdDevice, GsdModule, decode_dp_config_bytes, parse_gsd};
pub use master::{
    AcyclicRequest, AcyclicResponse, BusCycleSummary, BusFaultReason, DpDiagnostics, MasterState,
    ProfibusDpMaster, ProfibusTransport, SimulatedDpSlave, SimulatedProfibusBus, SlaveRuntimeStatus,
    SlaveState,
};

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use ferrite_core::{IecType, IecValue, TagEntry};
    use ferrite_project::Project;
    use ferrite_runtime::PlcRuntime;

    use super::*;

    fn build_single_slave_setup(
        watchdog_ms: u64,
        retry_limit: u8,
        recovery_backoff_ms: u64,
    ) -> Result<
        (
            ProfibusMasterConfig,
            ProfibusDpMaster<SimulatedProfibusBus>,
            ProfibusIoBridge,
        ),
        ProfibusError,
    > {
        let gsd = parse_gsd(DEFAULT_FERRITE_RIO_GSD)?;
        let config = ProfibusMasterConfig {
            master_address: 1,
            baud_rate: ProfibusBaudRate::B1500000,
            cycle_period_ms: 10,
            bus_watchdog_ms: 1000,
            retry_limit,
            recovery_backoff_ms,
            status_marker_offset: 100,
            status_tag_prefix: "PB".to_string(),
            slaves: vec![ProfibusSlaveConfig {
                name: "RIO_3".to_string(),
                station_address: 3,
                ident_number: 0x4650,
                gsd_path: None,
                modules: vec!["2B IN / 2B OUT".to_string()],
                io_mapping: IoSliceMapping {
                    input_offset: 16,
                    input_len: 2,
                    output_offset: 16,
                    output_len: 2,
                },
                watchdog_ms,
                diag_max_len: 32,
                user_prm_data: vec![0x01],
                dpv1_enabled: true,
                fail_safe_clear_inputs: true,
            }],
        };

        let cfg_bytes = gsd.validate_slave_config(&config.slaves[0], config.baud_rate)?;
        let mut bus = SimulatedProfibusBus::new();
        bus.insert_slave(SimulatedDpSlave::from_config(&config.slaves[0], cfg_bytes));

        let mut gsd_map = HashMap::new();
        gsd_map.insert(3, gsd);

        let master = ProfibusDpMaster::new(config.clone(), &gsd_map, bus, 1024)?;
        let bridge = ProfibusIoBridge::new(&config);
        Ok((config, master, bridge))
    }

    fn advance_to_data_exchange(master: &mut ProfibusDpMaster<SimulatedProfibusBus>) {
        // GsdValidated -> Parameterized -> Configured -> DataExchange
        master.poll_cycle(10);
        master.poll_cycle(20);
        master.poll_cycle(30);
    }

    #[test]
    fn test_station_address_and_io_overlap_validation() -> Result<(), Box<dyn std::error::Error>> {
        assert!(StationAddress::new_operational(0).is_ok());
        assert!(StationAddress::new_operational(125).is_ok());
        assert!(matches!(
            StationAddress::new_operational(126),
            Err(ProfibusError::ReservedStationAddress(126))
        ));
        assert!(matches!(
            StationAddress::new_operational(127),
            Err(ProfibusError::InvalidStationAddress(127))
        ));
        assert!(StationAddress::new_raw(126).is_ok());

        // Duplicate slave address
        let mut cfg = ProfibusMasterConfig::demo_default();
        cfg.slaves[1].station_address = 3;
        assert!(matches!(
            cfg.validate(1024),
            Err(ProfibusError::AddressConflict { address: 3, .. })
        ));

        // Slave shares master address
        let mut cfg = ProfibusMasterConfig::demo_default();
        cfg.slaves[0].station_address = cfg.master_address;
        assert!(matches!(
            cfg.validate(1024),
            Err(ProfibusError::AddressConflict { address: 1, .. })
        ));

        // Overlapping %I ranges
        let mut cfg = ProfibusMasterConfig::demo_default();
        cfg.slaves[1].io_mapping.input_offset = 17;
        assert!(matches!(
            cfg.validate(1024),
            Err(ProfibusError::IoMappingOverlap { area: "%I", .. })
        ));

        // Out-of-bounds %Q range
        let mut cfg = ProfibusMasterConfig::demo_default();
        cfg.slaves[0].io_mapping.output_offset = 1023;
        assert!(matches!(
            cfg.validate(1024),
            Err(ProfibusError::IoMappingOutOfBounds { area: "%Q", .. })
        ));

        // TOML roundtrip
        let valid = ProfibusMasterConfig::demo_default();
        let toml_text = valid.to_toml_string()?;
        let parsed = ProfibusMasterConfig::from_toml_str(&toml_text)?;
        assert_eq!(parsed, valid);
        Ok(())
    }

    #[test]
    fn test_fdl_frame_codec_and_fcs_rejection() -> Result<(), ProfibusError> {
        let sc = FdlFrame::ShortAck.encode()?;
        assert_eq!(sc, vec![SC]);
        assert_eq!(FdlFrame::decode(&sc)?, FdlFrame::ShortAck);

        let sd1 = FdlFrame::FixedNoData {
            da: 3,
            sa: 1,
            fc: 0x49,
        };
        let wire1 = sd1.encode()?;
        assert_eq!(FdlFrame::decode(&wire1)?, sd1);

        let sd2 = FdlFrame::Variable {
            da: 3,
            sa: 1,
            fc: FC_REQUEST_DATA_EXCHANGE,
            dsap: Some(SAP_SET_PRM),
            ssap: Some(SAP_SET_PRM),
            du: vec![0x88, 0x05, 0x0A, 0x0B, 0x46, 0x50, 0x00],
        };
        let mut wire2 = sd2.encode()?;
        assert_eq!(FdlFrame::decode(&wire2)?, sd2);

        // Corrupt FCS
        let fcs_idx = wire2.len() - 2;
        wire2[fcs_idx] ^= 0x01;
        assert!(matches!(
            FdlFrame::decode(&wire2),
            Err(ProfibusError::FcsMismatch { .. })
        ));

        // Corrupt LE != LEr
        wire2[fcs_idx] ^= 0x01;
        wire2[2] = wire2[1].wrapping_add(1);
        assert!(matches!(
            FdlFrame::decode(&wire2),
            Err(ProfibusError::LengthMismatch { .. })
        ));

        Ok(())
    }

    #[test]
    fn test_gsd_invalid_header_baud_ident_and_length_mismatch() -> Result<(), ProfibusError> {
        assert!(matches!(
            parse_gsd("Ident_Number = 0x1234\n"),
            Err(ProfibusError::GsdValidation(_))
        ));

        let limited_gsd = parse_gsd(
            r#"
            #Profibus_DP
            Vendor_Name = "Test"
            Model_Name = "SlowIO"
            Ident_Number = 0x2222
            9.6_supp = 1
            Max_Diag_Data_Len = 16
            Max_Input_Len = 4
            Max_Output_Len = 4
            Max_Module = 2
            Module = "2B IN / 2B OUT" 0x31
            EndModule
            "#,
        )?;

        let mut slave = ProfibusMasterConfig::demo_default().slaves[0].clone();
        slave.ident_number = 0x2222;
        slave.diag_max_len = 16;
        slave.dpv1_enabled = false;

        // Unsupported baud rate
        assert!(matches!(
            limited_gsd.validate_slave_config(&slave, ProfibusBaudRate::B12000000),
            Err(ProfibusError::GsdValidation(_))
        ));

        // Ident_Number mismatch
        slave.ident_number = 0x9999;
        assert!(matches!(
            limited_gsd.validate_slave_config(&slave, ProfibusBaudRate::B9600),
            Err(ProfibusError::IdentMismatch {
                station: 3,
                expected: 0x2222,
                got: 0x9999
            })
        ));

        // I/O length mismatch
        slave.ident_number = 0x2222;
        slave.io_mapping.input_len = 4;
        assert!(matches!(
            limited_gsd.validate_slave_config(&slave, ProfibusBaudRate::B9600),
            Err(ProfibusError::ConfigLengthMismatch {
                station: 3,
                expected_in: 2,
                expected_out: 2,
                actual_in: 4,
                actual_out: 2
            })
        ));

        // Special format config byte: 1B out + 2B in (0xC0, 0x00, 0x01)
        assert_eq!(decode_dp_config_bytes(&[0xC0, 0x00, 0x01])?, (2, 1));
        Ok(())
    }

    #[test]
    fn test_cyclic_io_exchange_with_plc_runtime() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "ferrite_pb_cyclic_{}_{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        let mut project = Project::scaffold(&dir, "pb_cyclic_test")?;
        project.global_tags.tags.push(TagEntry {
            name: "PB_Bus_Fault".to_string(),
            data_type: IecType::Bool,
            address: None,
            initial_value: IecValue::Bool(false),
            value: Some(IecValue::Bool(false)),
            forced: None,
            retain: false,
            read_only_outside_sfc: false,
            comment: "PROFIBUS bus fault flag".to_string(),
        });
        project.global_tags.tags.push(TagEntry {
            name: "PB_Slave_3_OK".to_string(),
            data_type: IecType::Bool,
            address: None,
            initial_value: IecValue::Bool(false),
            value: Some(IecValue::Bool(false)),
            forced: None,
            retain: false,
            read_only_outside_sfc: false,
            comment: "Station 3 healthy".to_string(),
        });
        project.add_pou("pb_mirror", ferrite_core::LanguageKind::St)?;
        let st_prog = ferrite_lang_st::StProgram::parse(
            "pb_mirror",
            "%QB16 := %IB16;\n%QB17 := %IB17;",
        )?;
        project
            .pous
            .insert("pb_mirror".to_string(), ferrite_project::PouSource::St(st_prog));
        let mut rt = PlcRuntime::from_project(&project)?;
        let (_cfg, mut master, bridge) = build_single_slave_setup(500, 3, 200)?;

        master.set_operate(true);
        advance_to_data_exchange(&mut master);
        if let Some(s) = master.transport_mut().slave_mut(3) {
            s.input_data = vec![0x3C, 0xA5];
        }

        // Cycle 1: slave inputs -> master -> bridge -> PLC %IB16..17 -> ST copies to %QB16..17
        master.poll_cycle(40);
        bridge.publish_from_master(&mut master);
        assert!(bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags)));
        assert_eq!(rt.read_value("PB_Bus_Fault")?, IecValue::Bool(false));
        assert_eq!(rt.read_value("PB_Slave_3_OK")?, IecValue::Bool(true));

        rt.step_scan()?;
        assert!(bridge.sync_from_plc(&rt.process_image));

        // Cycle 2: bridge outputs -> master -> slave output_data
        bridge.publish_from_master(&mut master);
        master.poll_cycle(50);
        let slave_out = master
            .transport_mut()
            .slave(3)
            .map(|s| s.output_data.clone());
        assert_eq!(slave_out, Some(vec![0x3C, 0xA5]));

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn test_slave_dropout_alarm_and_recovery() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "ferrite_pb_recovery_{}_{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        let mut project = Project::scaffold(&dir, "pb_recovery_test")?;
        for name in ["PB_Bus_Fault", "PB_Slave_3_Fault"] {
            project.global_tags.tags.push(TagEntry {
                name: name.to_string(),
                data_type: IecType::Bool,
                address: None,
                initial_value: IecValue::Bool(false),
                value: Some(IecValue::Bool(false)),
                forced: None,
                retain: false,
                read_only_outside_sfc: false,
                comment: String::new(),
            });
        }
        let mut rt = PlcRuntime::from_project(&project)?;
        let (cfg, mut master, bridge) = build_single_slave_setup(500, 2, 100)?;
        for alarm in build_profibus_alarm_definitions(&cfg) {
            rt.register_alarm_definition(alarm);
        }

        master.set_operate(true);
        advance_to_data_exchange(&mut master);
        if let Some(s) = master.transport_mut().slave_mut(3) {
            s.input_data = vec![0x77, 0x88];
        }
        master.poll_cycle(40);
        assert_eq!(master.slave_inputs(3), Some([0x77, 0x88].as_slice()));

        // Drop slave 3 -> Faulted(SlaveDropout), inputs fail-safe cleared, alarm active
        if let Some(s) = master.transport_mut().slave_mut(3) {
            s.online = false;
            s.parameterized = false;
            s.configured = false;
        }
        let summary = master.poll_cycle(60);
        assert!(summary.bus_fault);
        assert_eq!(master.master_state(), MasterState::BusFault);
        assert_eq!(
            master.slave_statuses()[0].state,
            SlaveState::Faulted(BusFaultReason::SlaveDropout)
        );
        assert_eq!(master.slave_inputs(3), Some([0x00, 0x00].as_slice()));

        bridge.publish_from_master(&mut master);
        assert!(bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags)));
        assert_eq!(rt.process_image.read_marker_byte(100)? & 0x02, 0x02);
        rt.step_scan()?;
        assert!(
            rt.alarms
                .iter()
                .any(|a| a.definition.id == "PB_BUS_FAULT" && a.state.is_active())
        );

        // Restore slave 3 after backoff -> Recovering -> Parameterized -> Configured -> DataExchange
        if let Some(s) = master.transport_mut().slave_mut(3) {
            s.online = true;
            s.input_data = vec![0x11, 0x22];
        }
        master.poll_cycle(170); // Faulted -> Recovering
        master.poll_cycle(180); // Recovering -> Parameterized
        master.poll_cycle(190); // Parameterized -> Configured
        let recovered = master.poll_cycle(200); // Configured -> DataExchange
        assert!(!recovered.bus_fault);
        assert_eq!(master.master_state(), MasterState::Operate);
        assert_eq!(master.slave_statuses()[0].state, SlaveState::DataExchange);
        master.poll_cycle(210);
        assert_eq!(master.slave_inputs(3), Some([0x11, 0x22].as_slice()));

        // Acknowledge and verify alarm clears back to Normal
        rt.acknowledge_all_alarms();
        bridge.publish_from_master(&mut master);
        bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags));
        rt.step_scan()?;
        assert!(
            rt.alarms
                .iter()
                .all(|a| !a.state.is_active())
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn test_watchdog_timeout_and_fcs_errors() -> Result<(), ProfibusError> {
        let (_cfg, mut master, _bridge) = build_single_slave_setup(100, 2, 200)?;
        master.set_operate(true);
        advance_to_data_exchange(&mut master);

        // Inject single FCS error (stays in DataExchange because retry_limit = 2)
        if let Some(s) = master.transport_mut().slave_mut(3) {
            s.corrupt_next_fcs = true;
        }
        master.poll_cycle(40);
        assert_eq!(master.slave_statuses()[0].fcs_errors, 1);
        assert_eq!(master.slave_statuses()[0].state, SlaveState::DataExchange);

        // Watchdog expires when polled after elapsed >= 100 ms
        let summary = master.poll_cycle(150);
        assert!(summary.bus_fault);
        assert_eq!(
            master.slave_statuses()[0].state,
            SlaveState::Faulted(BusFaultReason::WatchdogTimeout)
        );
        Ok(())
    }

    #[test]
    fn test_acyclic_dpv1_diagnostics_and_parameters() -> Result<(), ProfibusError> {
        let (_cfg, mut master, _bridge) = build_single_slave_setup(500, 3, 200)?;
        advance_to_data_exchange(&mut master);

        if let Some(s) = master.transport_mut().slave_mut(3) {
            s.ext_diag = vec![0xDE, 0xAD];
        }

        match master.execute_acyclic(AcyclicRequest::ReadDiagnostics { station: 3 })? {
            AcyclicResponse::Diagnostics(diag) => {
                assert_eq!(diag.ident_number, 0x4650);
                assert!(diag.has_ext_diag());
                assert_eq!(diag.ext_diag, vec![0xDE, 0xAD]);
            }
            other => panic!("unexpected diag response: {other:?}"),
        }

        match master.execute_acyclic(AcyclicRequest::WriteParameter {
            station: 3,
            slot: 1,
            index: 10,
            data: vec![0x01, 0x02, 0x03],
        })? {
            AcyclicResponse::WriteAck { slot: 1, index: 10 } => {}
            other => panic!("unexpected write ack: {other:?}"),
        }

        match master.execute_acyclic(AcyclicRequest::ReadParameter {
            station: 3,
            slot: 1,
            index: 10,
            length: 3,
        })? {
            AcyclicResponse::ParameterData {
                slot: 1,
                index: 10,
                data,
            } => assert_eq!(data, vec![0x01, 0x02, 0x03]),
            other => panic!("unexpected read response: {other:?}"),
        }

        assert!(matches!(
            master.execute_acyclic(AcyclicRequest::ReadParameter {
                station: 3,
                slot: 9,
                index: 99,
                length: 4,
            }),
            Err(ProfibusError::AcyclicFault {
                station: 3,
                error_code_1: 0xB2,
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn test_background_bus_service_demo_lifecycle() -> Result<(), ProfibusError> {
        let (service, bridge) = ProfibusBusService::start_demo()?;
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut ready = false;
        while Instant::now() < deadline {
            if let Some(snap) = bridge.telemetry_snapshot()
                && snap.active_slaves == 2
                && snap.master_state == MasterState::Operate
            {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(ready, "demo PROFIBUS bus should bring both slaves to DataExchange");

        let diag = service.request_acyclic(
            AcyclicRequest::ReadDiagnostics { station: 3 },
            Duration::from_secs(1),
        )?;
        assert!(matches!(diag, AcyclicResponse::Diagnostics(d) if d.ident_number == 0x4650));

        drop(service);
        Ok(())
    }
}
