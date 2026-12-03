PROGRAM math_pid
    (* 1. Parallel Fill & Reagent Dosing (~5s / 100 scans at 50ms) *)
    IF Fill_Valve AND Permissive_OK THEN
        IF Tank_Level < 80 THEN
            Tank_Level := Tank_Level + 1;
        END_IF;
    END_IF;

    Fill_Timer(IN := Dosing_Valve AND Permissive_OK, PT := T#5s, Q => Reagent_Ready);

    (* 2. Large-Volume Thermal Model driven by FBD Temp_PID (PID_MIXED -> Heater_Power 0..100%) *)
    IF Heater_On AND Permissive_OK THEN
        (* Large thermal mass: ~0.35 C/scan at 100% PID output minus ambient loss -> ~5.2s from 25C to 60C *)
        Tank_Temp := Tank_Temp + (Heater_Power * 0.0038) - ((Tank_Temp - 25.0) * 0.001);
        IF Tank_Temp >= 60.0 THEN
            Mix_Done := TRUE;
        END_IF;
    ELSE
        (* Gradual cooling during CIP rinse / drain or ambient standby *)
        IF Drain_Valve OR cip_clean.X1.state THEN
            IF Tank_Temp > 25.4 THEN
                Tank_Temp := Tank_Temp - 0.35;
            ELSE
                Tank_Temp := 25.0;
            END_IF;
        ELSIF Tank_Temp > 25.1 THEN
            Tank_Temp := Tank_Temp - 0.05;
        ELSE
            Tank_Temp := 25.0;
        END_IF;
    END_IF;

    (* 3. Gradual Drain & CIP Rinse (~4.0s / 80 scans to drain from 80 to 0) *)
    IF Drain_Valve OR cip_clean.X1.state THEN
        IF Tank_Level > 0 THEN
            Tank_Level := Tank_Level - 1;
        END_IF;
        IF Tank_Level = 0 THEN
            Reagent_Ready := FALSE;
            Mix_Done := FALSE;
        END_IF;
    END_IF;
END_PROGRAM
