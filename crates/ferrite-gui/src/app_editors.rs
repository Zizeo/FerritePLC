use std::collections::HashMap;
use std::time::Instant;

use iced::widget::{scrollable, text_editor};
use iced::{Task, Vector};

use ferrite_core::{
    DirectAddress, FbInstance, IecType, IecValue, MemoryArea, StandardFbKind, TagEntry,
};
use ferrite_lang_fbd::{FbdBlock, FbdBlockKind, FbdInputSource};
use ferrite_lang_ld::{CoilKind, ContactKind, LdCoil, LdCompareOp, LdElement, LdMathOp, LdRung};
use ferrite_lang_sfc::{
    ActionQualifier, ConvergenceKind, DivergenceKind, SfcAction, SfcStep, SfcTransition, StepKind,
};
use ferrite_lang_st::parse_st_statements;
use ferrite_project::PouSource;

use crate::app::{FerriteStudioApp, HISTORY_COALESCE, Message, WorkspaceTab};
use crate::canvas_fbd::delete_fbd_block;
use crate::canvas_ld::{LdBranchPathSegment, LdDropTarget, LdElementKey, lookup_element_mut};

type FbdNewKindDefaults = (
    FbdBlockKind,
    String,
    HashMap<String, FbdInputSource>,
    Option<(String, StandardFbKind)>,
);

fn sfc_extract_num(id: &str) -> Option<usize> {
    let s = id.trim_start_matches(|c: char| !c.is_ascii_digit());
    let num_str: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    num_str.parse::<usize>().ok()
}

fn sfc_next_step_num(sfc: &ferrite_lang_sfc::SfcProgram) -> usize {
    sfc.steps
        .iter()
        .filter_map(|s| sfc_extract_num(&s.id))
        .max()
        .unwrap_or(0)
        + 1
}

fn sfc_next_transition_num(sfc: &ferrite_lang_sfc::SfcProgram) -> usize {
    sfc.transitions
        .iter()
        .filter_map(|t| sfc_extract_num(&t.id))
        .max()
        .unwrap_or(0)
        + 1
}

fn remove_from_elements(
    elements: &mut Vec<LdElement>,
    branch_path: &[LdBranchPathSegment],
    index: usize,
) {
    if branch_path.is_empty() {
        if index < elements.len() {
            elements.remove(index);
        }
    } else {
        let seg = branch_path[0];
        if let Some(LdElement::Branch { paths }) = elements.get_mut(seg.branch_idx)
            && let Some(sub_path) = paths.get_mut(seg.path_idx)
        {
            remove_from_elements(sub_path, &branch_path[1..], index);
        }
    }
}

fn take_from_elements(
    elements: &mut Vec<LdElement>,
    branch_path: &[LdBranchPathSegment],
    index: usize,
) -> Option<LdElement> {
    if branch_path.is_empty() {
        if index < elements.len() {
            Some(elements.remove(index))
        } else {
            None
        }
    } else {
        let seg = branch_path[0];
        if let Some(LdElement::Branch { paths }) = elements.get_mut(seg.branch_idx)
            && let Some(sub_path) = paths.get_mut(seg.path_idx)
        {
            take_from_elements(sub_path, &branch_path[1..], index)
        } else {
            None
        }
    }
}

fn insert_into_elements(
    elements: &mut Vec<LdElement>,
    branch_path: &[LdBranchPathSegment],
    index: usize,
    new_elem: LdElement,
) -> Option<usize> {
    if branch_path.is_empty() {
        let idx = index.min(elements.len());
        elements.insert(idx, new_elem);
        Some(idx)
    } else {
        let seg = branch_path[0];
        if let Some(LdElement::Branch { paths }) = elements.get_mut(seg.branch_idx)
            && let Some(sub_path) = paths.get_mut(seg.path_idx)
        {
            insert_into_elements(sub_path, &branch_path[1..], index, new_elem)
        } else {
            None
        }
    }
}

fn wrap_in_new_branch(
    elements: &mut Vec<LdElement>,
    branch_path: &[LdBranchPathSegment],
    index: usize,
    added_elem: LdElement,
) {
    if branch_path.is_empty() {
        if index < elements.len() {
            if let LdElement::Branch { paths } = &mut elements[index] {
                paths.push(vec![added_elem]);
            } else {
                let existing = elements.remove(index);
                elements.insert(
                    index,
                    LdElement::Branch {
                        paths: vec![vec![existing], vec![added_elem]],
                    },
                );
            }
        } else {
            elements.push(added_elem);
        }
    } else if branch_path.len() == 1 {
        let seg = branch_path[0];
        if let Some(LdElement::Branch { paths }) = elements.get_mut(seg.branch_idx)
            && let Some(sub_path) = paths.get_mut(seg.path_idx)
        {
            // When the targeted branch leg has a single non-branch element, connect the new
            // branch leg directly to the existing branch on the same level rather than nesting.
            if sub_path.len() == 1 && !matches!(sub_path.first(), Some(LdElement::Branch { .. })) {
                paths.insert(seg.path_idx + 1, vec![added_elem]);
            } else {
                wrap_in_new_branch(sub_path, &[], index, added_elem);
            }
        }
    } else {
        let seg = branch_path[0];
        if let Some(LdElement::Branch { paths }) = elements.get_mut(seg.branch_idx)
            && let Some(sub_path) = paths.get_mut(seg.path_idx)
        {
            wrap_in_new_branch(sub_path, &branch_path[1..], index, added_elem);
        }
    }
}

fn dissolve_branches_recursive(elements: &mut Vec<LdElement>) {
    let mut new_elements = Vec::with_capacity(elements.len());
    for elem in elements.drain(..) {
        match elem {
            LdElement::Branch { mut paths } => {
                for path in &mut paths {
                    dissolve_branches_recursive(path);
                }
                paths.retain(|p| !p.is_empty());
                if paths.is_empty() {
                    // Drop empty branch
                } else if paths.len() == 1 {
                    // Dissolve single path into parent line
                    if let Some(single_path) = paths.pop() {
                        new_elements.extend(single_path);
                    }
                } else {
                    new_elements.push(LdElement::Branch { paths });
                }
            }
            other => new_elements.push(other),
        }
    }
    *elements = new_elements;
}


impl FerriteStudioApp {
    /// Computes the next free world-pixel `[x, y]` slot near the mirrored
    /// viewport center for `pou_name`, falling back to `(400, 300)` when the
    /// canvas has not reported a viewport yet.
    pub fn fbd_next_block_position(&self, pou_name: &str) -> [i32; 2] {
        let (pan, zoom, size) = self.fbd_viewport.get(pou_name).copied().unwrap_or((
            Vector::default(),
            1.0,
            iced::Size::new(800.0, 600.0),
        ));
        let eff_zoom = if zoom.is_finite() && zoom > 0.0 {
            zoom.clamp(0.25, 3.0)
        } else {
            1.0
        };
        let center = iced::Point::new(
            (size.width * 0.5 - pan.x) / eff_zoom,
            (size.height * 0.5 - pan.y) / eff_zoom,
        );
        let existing = if let Some(PouSource::Fbd(fbd)) = self.project.pous.get(pou_name) {
            let defaults = crate::canvas_fbd::compute_default_block_positions(fbd);
            fbd.blocks
                .iter()
                .filter_map(|blk| {
                    let origin = blk
                        .grid_pos
                        .map(|[x, y]| iced::Point::new(x as f32, y as f32))
                        .or_else(|| defaults.get(&blk.id).copied())?;
                    let b_size = crate::fbd_geometry::block_size(blk, &fbd.composites);
                    Some(iced::Rectangle::new(origin, b_size))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        crate::fbd_geometry::place_new_block(center, &existing)
    }

    /// Computes the creation defaults for a new FBD block of `kind`.
    ///
    /// Returns the (possibly uniquified) kind, the block id to use, the default
    /// input sources, and — for `StandardFb` kinds — the instance to register in
    /// the project's FB instance table. `exclude_block_id` names a block whose id
    /// must not count as an instance-name collision (used when re-kinding an
    /// existing block in place).
    fn fbd_resolve_new_kind(
        fbd: &ferrite_lang_fbd::FbdProgram,
        instances: &[FbInstance],
        mut kind: FbdBlockKind,
        next_block_id: &str,
        exclude_block_id: Option<&str>,
    ) -> FbdNewKindDefaults {
        let instance_taken = |name: &str| {
            fbd.blocks
                .iter()
                .any(|b| b.id == name && Some(b.id.as_str()) != exclude_block_id)
                || instances.iter().any(|fb| fb.name == name)
        };

        if let FbdBlockKind::StandardFb {
            ref mut instance, ..
        } = kind
            && instance_taken(instance)
        {
            let prefix = if let Some(pos) = instance.rfind('_') {
                instance[..=pos].to_string()
            } else {
                format!("{instance}_")
            };
            let mut candidate = 1;
            while instance_taken(&format!("{prefix}{candidate}")) {
                candidate += 1;
            }
            *instance = format!("{prefix}{candidate}");
        }

        let next_block_id = next_block_id.to_string();
        match &kind {
            FbdBlockKind::StandardFb {
                instance,
                fb_type: Some(k),
            } if k.is_corrector() => {
                let mut ins = HashMap::new();
                ins.insert(
                    "SP".to_string(),
                    FbdInputSource::Value {
                        expr: "60.0".to_string(),
                    },
                );
                ins.insert(
                    "PV".to_string(),
                    FbdInputSource::Value {
                        expr: "0.0".to_string(),
                    },
                );
                ins.insert(
                    "KP".to_string(),
                    FbdInputSource::Value {
                        expr: "2.0".to_string(),
                    },
                );
                if k.has_integral() {
                    ins.insert(
                        "TI".to_string(),
                        FbdInputSource::Value {
                            expr: "5.0".to_string(),
                        },
                    );
                }
                if k.has_derivative() {
                    ins.insert(
                        "TD".to_string(),
                        FbdInputSource::Value {
                            expr: "0.5".to_string(),
                        },
                    );
                }
                (
                    kind.clone(),
                    instance.clone(),
                    ins,
                    Some((instance.clone(), *k)),
                )
            }
            FbdBlockKind::StandardFb {
                instance,
                fb_type: Some(k),
            } => {
                let mut ins = HashMap::new();
                match k {
                    StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp => {
                        ins.insert(
                            "IN".to_string(),
                            FbdInputSource::Value {
                                expr: "TRUE".to_string(),
                            },
                        );
                        ins.insert(
                            "PT".to_string(),
                            FbdInputSource::Value {
                                expr: "T#1s".to_string(),
                            },
                        );
                    }
                    StandardFbKind::Ctu => {
                        ins.insert(
                            "CU".to_string(),
                            FbdInputSource::Value {
                                expr: "FALSE".to_string(),
                            },
                        );
                        ins.insert(
                            "R".to_string(),
                            FbdInputSource::Value {
                                expr: "FALSE".to_string(),
                            },
                        );
                        ins.insert(
                            "PV".to_string(),
                            FbdInputSource::Value {
                                expr: "10".to_string(),
                            },
                        );
                    }
                    StandardFbKind::Ctd => {
                        ins.insert(
                            "CD".to_string(),
                            FbdInputSource::Value {
                                expr: "FALSE".to_string(),
                            },
                        );
                        ins.insert(
                            "LD".to_string(),
                            FbdInputSource::Value {
                                expr: "FALSE".to_string(),
                            },
                        );
                        ins.insert(
                            "PV".to_string(),
                            FbdInputSource::Value {
                                expr: "10".to_string(),
                            },
                        );
                    }
                    StandardFbKind::Ctud => {
                        for (p, v) in [
                            ("CU", "FALSE"),
                            ("CD", "FALSE"),
                            ("R", "FALSE"),
                            ("LD", "FALSE"),
                            ("PV", "10"),
                        ] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::Blink => {
                        for (p, v) in [
                            ("ENABLE", "TRUE"),
                            ("TIMELOW", "T#500ms"),
                            ("TIMEHIGH", "T#500ms"),
                        ] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::Hysteresis => {
                        for (p, v) in [("IN", "0.0"), ("LOW", "20.0"), ("HIGH", "80.0")] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::RampReal => {
                        for (p, v) in [
                            ("IN", "100.0"),
                            ("ASC", "10.0"),
                            ("DSC", "10.0"),
                            ("RESET", "FALSE"),
                        ] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::ScaleLin => {
                        for (p, v) in [
                            ("IN", "0.0"),
                            ("IN_MIN", "0.0"),
                            ("IN_MAX", "27648.0"),
                            ("OUT_MIN", "0.0"),
                            ("OUT_MAX", "100.0"),
                        ] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::Sr => {
                        for (p, v) in [("S1", "FALSE"), ("R", "FALSE")] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::Rs => {
                        for (p, v) in [("S", "FALSE"), ("R1", "FALSE")] {
                            ins.insert(
                                p.to_string(),
                                FbdInputSource::Value {
                                    expr: v.to_string(),
                                },
                            );
                        }
                    }
                    StandardFbKind::RTrig | StandardFbKind::FTrig => {
                        ins.insert(
                            "CLK".to_string(),
                            FbdInputSource::Value {
                                expr: "FALSE".to_string(),
                            },
                        );
                    }
                    _ => {
                        ins.insert(
                            "IN1".to_string(),
                            FbdInputSource::Value {
                                expr: "TRUE".to_string(),
                            },
                        );
                    }
                }
                (
                    kind.clone(),
                    instance.clone(),
                    ins,
                    Some((instance.clone(), *k)),
                )
            }
            FbdBlockKind::Composite { type_name } => {
                let mut ins = HashMap::new();
                if let Some(comp) = fbd.composites.iter().find(|c| &c.name == type_name) {
                    for pin in &comp.input_pins {
                        ins.insert(
                            pin.clone(),
                            FbdInputSource::Value {
                                expr: "FALSE".to_string(),
                            },
                        );
                    }
                }
                if ins.is_empty() {
                    ins.insert(
                        "IN1".to_string(),
                        FbdInputSource::Value {
                            expr: "FALSE".to_string(),
                        },
                    );
                }
                (kind, next_block_id, ins, None)
            }
            FbdBlockKind::Not => {
                let mut ins = HashMap::new();
                ins.insert(
                    "IN1".to_string(),
                    FbdInputSource::Value {
                        expr: "TRUE".to_string(),
                    },
                );
                (kind, next_block_id, ins, None)
            }
            _ => {
                let mut ins = HashMap::new();
                ins.insert(
                    "IN1".to_string(),
                    FbdInputSource::Value {
                        expr: "TRUE".to_string(),
                    },
                );
                ins.insert(
                    "IN2".to_string(),
                    FbdInputSource::Value {
                        expr: "TRUE".to_string(),
                    },
                );
                (kind, next_block_id, ins, None)
            }
        }
    }

    /// Per-kind input remap used by `FbdChangeKind` when retargeting between
    /// operator families: variadic operators keep `IN1..INk`, `Not` keeps exactly
    /// one input, comparisons and binary arithmetic keep two.
    fn remap_inputs_for_kind(
        kind: &FbdBlockKind,
        old: &HashMap<String, FbdInputSource>,
    ) -> HashMap<String, FbdInputSource> {
        let default_true = || FbdInputSource::Value {
            expr: "TRUE".to_string(),
        };
        match kind {
            FbdBlockKind::And
            | FbdBlockKind::Or
            | FbdBlockKind::Xor
            | FbdBlockKind::Add
            | FbdBlockKind::Mul => {
                // Variadic: keep the existing IN1..INk pins, padding up to two.
                let mut inputs: HashMap<String, FbdInputSource> = old
                    .iter()
                    .filter(|(k, _)| {
                        k.len() > 2
                            && k.starts_with("IN")
                            && k[2..].chars().all(|c| c.is_ascii_digit())
                    })
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if inputs.is_empty() {
                    // Nothing IN-numbered to keep: fall back to the old inputs as-is.
                    inputs = old.clone();
                }
                let mut n = inputs.len() + 1;
                while inputs.len() < 2 {
                    inputs.entry(format!("IN{n}")).or_insert_with(default_true);
                    n += 1;
                }
                inputs
            }
            FbdBlockKind::Not => {
                let mut inputs = HashMap::new();
                let kept = old
                    .get("IN1")
                    .cloned()
                    .or_else(|| old.values().next().cloned())
                    .unwrap_or_else(default_true);
                inputs.insert("IN1".to_string(), kept);
                inputs
            }
            FbdBlockKind::Sub
            | FbdBlockKind::Div
            | FbdBlockKind::Gt
            | FbdBlockKind::Ge
            | FbdBlockKind::Lt
            | FbdBlockKind::Le
            | FbdBlockKind::Eq
            | FbdBlockKind::Ne => {
                let mut inputs = HashMap::new();
                inputs.insert(
                    "IN1".to_string(),
                    old.get("IN1").cloned().unwrap_or_else(default_true),
                );
                inputs.insert(
                    "IN2".to_string(),
                    old.get("IN2").cloned().unwrap_or_else(default_true),
                );
                inputs
            }
            _ => old.clone(),
        }
    }

    pub fn perform_ld_delete(&mut self, pou_name: &str, keys: &[LdElementKey]) {
        let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(pou_name) else {
            return;
        };

        let mut rungs_to_delete = Vec::new();
        let mut coils_to_delete = Vec::new();
        let mut contacts_to_delete = Vec::new();

        for key in keys {
            match key {
                LdElementKey::Rung(r_idx) => rungs_to_delete.push(*r_idx),
                LdElementKey::Coil { rung, index } => coils_to_delete.push((*rung, *index)),
                LdElementKey::Contact {
                    rung,
                    branch_path,
                    index,
                }
                | LdElementKey::Branch {
                    rung,
                    branch_path,
                    index,
                }
                | LdElementKey::InlineFb {
                    rung,
                    branch_path,
                    index,
                } => {
                    contacts_to_delete.push((*rung, branch_path.clone(), *index));
                }
            }
        }

        rungs_to_delete.sort_unstable();
        rungs_to_delete.dedup();

        // 1. Skip items whose entire rung is scheduled for deletion
        coils_to_delete.retain(|(r_idx, _)| !rungs_to_delete.contains(r_idx));
        contacts_to_delete.retain(|(r_idx, _, _)| !rungs_to_delete.contains(r_idx));

        // 2. Filter out child elements if a parent branch is also scheduled for deletion
        let branches_to_delete: Vec<(usize, Vec<LdBranchPathSegment>, usize)> = keys
            .iter()
            .filter_map(|k| match k {
                LdElementKey::Branch {
                    rung,
                    branch_path,
                    index,
                } => Some((*rung, branch_path.clone(), *index)),
                _ => None,
            })
            .collect();

        contacts_to_delete.retain(|(r_idx, bp, _)| {
            for (br_r, br_bp, br_idx) in &branches_to_delete {
                if r_idx == br_r
                    && bp.len() > br_bp.len()
                    && bp[..br_bp.len()] == br_bp[..]
                    && let Some(next_seg) = bp.get(br_bp.len())
                    && next_seg.branch_idx == *br_idx
                {
                    return false;
                }
            }
            true
        });

        // 3. Delete coils first in descending index order
        coils_to_delete.sort_by_key(|a| std::cmp::Reverse(a.1));
        for (r_idx, c_idx) in coils_to_delete {
            if let Some(rung) = ld.rungs.get_mut(r_idx)
                && c_idx < rung.coils.len()
            {
                rung.coils.remove(c_idx);
            }
        }

        // 4. Delete contacts/branches: deepest branches first, then descending index
        contacts_to_delete.sort_by(|a, b| {
            b.1.len()
                .cmp(&a.1.len())
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| b.2.cmp(&a.2))
        });
        for (r_idx, branch_path, c_idx) in contacts_to_delete {
            if let Some(rung) = ld.rungs.get_mut(r_idx) {
                remove_from_elements(&mut rung.elements, &branch_path, c_idx);
            }
        }

        // 5. Dissolve redundant / empty branches
        for rung in &mut ld.rungs {
            dissolve_branches_recursive(&mut rung.elements);
        }

        // 6. Delete whole rungs LAST in descending order
        for r_idx in rungs_to_delete.into_iter().rev() {
            if r_idx < ld.rungs.len() {
                ld.rungs.remove(r_idx);
            }
        }

        self.ld_selected = None;
        self.ld_selected_elements.clear();
        self.track_history();
        self.recompile_runtime();
        self.modified = true;
    }

    pub fn perform_ld_move(&mut self, pou_name: &str, keys: &[LdElementKey], target: LdDropTarget) {
        let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(pou_name) else {
            return;
        };

        // Guard against mixed dragging
        let has_coil = keys.iter().any(|k| matches!(k, LdElementKey::Coil { .. }));
        let has_contact = keys.iter().any(|k| {
            matches!(
                k,
                LdElementKey::Contact { .. }
                    | LdElementKey::Branch { .. }
                    | LdElementKey::InlineFb { .. }
            )
        });
        if has_coil && has_contact {
            return;
        }

        let mut extracted_contacts = Vec::new();
        let mut extracted_coils = Vec::new();

        let mut sorted_keys = keys.to_vec();
        sorted_keys.sort_by(|a, b| {
            let (depth_a, idx_a) = match a {
                LdElementKey::Contact {
                    branch_path, index, ..
                }
                | LdElementKey::Branch {
                    branch_path, index, ..
                }
                | LdElementKey::InlineFb {
                    branch_path, index, ..
                } => (branch_path.len(), *index),
                LdElementKey::Coil { index, .. } => (0, *index),
                _ => (0, 0),
            };
            let (depth_b, idx_b) = match b {
                LdElementKey::Contact {
                    branch_path, index, ..
                }
                | LdElementKey::Branch {
                    branch_path, index, ..
                }
                | LdElementKey::InlineFb {
                    branch_path, index, ..
                } => (branch_path.len(), *index),
                LdElementKey::Coil { index, .. } => (0, *index),
                _ => (0, 0),
            };
            depth_b.cmp(&depth_a).then_with(|| idx_b.cmp(&idx_a))
        });

        for key in &sorted_keys {
            match key {
                LdElementKey::Contact {
                    rung,
                    branch_path,
                    index,
                }
                | LdElementKey::Branch {
                    rung,
                    branch_path,
                    index,
                }
                | LdElementKey::InlineFb {
                    rung,
                    branch_path,
                    index,
                } => {
                    if let Some(r) = ld.rungs.get_mut(*rung)
                        && let Some(elem) = take_from_elements(&mut r.elements, branch_path, *index)
                    {
                        extracted_contacts.push(elem);
                    }
                }
                LdElementKey::Coil { rung, index } => {
                    if let Some(r) = ld.rungs.get_mut(*rung)
                        && *index < r.coils.len()
                    {
                        extracted_coils.push(r.coils.remove(*index));
                    }
                }
                _ => {}
            }
        }

        match target {
            LdDropTarget::BeforeElement {
                rung,
                branch_path,
                index,
            } => {
                if let Some(r) = ld.rungs.get_mut(rung) {
                    for elem in extracted_contacts.into_iter().rev() {
                        insert_into_elements(&mut r.elements, &branch_path, index, elem);
                    }
                }
            }
            LdDropTarget::AfterElement {
                rung,
                branch_path,
                index,
            } => {
                if let Some(r) = ld.rungs.get_mut(rung) {
                    for elem in extracted_contacts.into_iter().rev() {
                        insert_into_elements(&mut r.elements, &branch_path, index + 1, elem);
                    }
                }
            }
            LdDropTarget::NewBranch {
                rung,
                branch_path,
                index,
            } => {
                if let Some(r) = ld.rungs.get_mut(rung) {
                    for elem in extracted_contacts {
                        wrap_in_new_branch(&mut r.elements, &branch_path, index, elem);
                    }
                }
            }
            LdDropTarget::CoilSlot { rung, index } => {
                if let Some(r) = ld.rungs.get_mut(rung) {
                    for coil in extracted_coils.into_iter().rev() {
                        let idx = index.min(r.coils.len());
                        r.coils.insert(idx, coil);
                    }
                }
            }
            LdDropTarget::NewRung { index } => {
                let new_idx = index.min(ld.rungs.len());
                ld.rungs.insert(
                    new_idx,
                    LdRung {
                        id: format!("R{}", ld.rungs.len()),
                        comment: String::new(),
                        elements: extracted_contacts,
                        coils: extracted_coils,
                    },
                );
            }
        }

        // Dissolve redundant branches only AFTER re-insertion is complete
        for rung in &mut ld.rungs {
            dissolve_branches_recursive(&mut rung.elements);
        }

        self.ld_selected = None;
        self.ld_selected_elements.clear();
        self.track_history();
        self.recompile_runtime();
        self.modified = true;
    }

    pub fn perform_ld_add_contact(
        &mut self,
        pou_name: &str,
        r_idx: usize,
        symbol: String,
        kind: ContactKind,
    ) {
        let selected_target = self
            .ld_selected
            .as_ref()
            .filter(|(p, _)| p == pou_name)
            .map(|(_, k)| k)
            .or_else(|| self.ld_selected_elements.last())
            .and_then(|k| match k {
                LdElementKey::Contact {
                    rung,
                    branch_path,
                    index,
                }
                | LdElementKey::InlineFb {
                    rung,
                    branch_path,
                    index,
                }
                | LdElementKey::Branch {
                    rung,
                    branch_path,
                    index,
                } if *rung == r_idx => Some((branch_path.clone(), *index + 1)),
                _ => None,
            });

        let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(pou_name) else {
            return;
        };
        let Some(rung) = ld.rungs.get_mut(r_idx) else {
            return;
        };

        let new_elem = LdElement::Contact { symbol, kind };
        let new_key = if let Some((bp, insert_idx)) = selected_target
            && let Some(actual_idx) =
                insert_into_elements(&mut rung.elements, &bp, insert_idx, new_elem.clone())
        {
            LdElementKey::Contact {
                rung: r_idx,
                branch_path: bp,
                index: actual_idx,
            }
        } else {
            let actual_idx = rung.elements.len();
            rung.elements.push(new_elem);
            LdElementKey::Contact {
                rung: r_idx,
                branch_path: Vec::new(),
                index: actual_idx,
            }
        };

        self.ld_selected = Some((pou_name.to_string(), new_key.clone()));
        self.ld_selected_elements = vec![new_key];
        self.track_history();
        self.recompile_runtime();
        self.modified = true;
    }

    pub fn perform_ld_add_parallel_branch(
        &mut self,
        pou_name: &str,
        rung_idx: usize,
        path: &[LdBranchPathSegment],
        elem_idx: Option<usize>,
    ) {
        let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(pou_name) else {
            return;
        };
        let Some(rung) = ld.rungs.get_mut(rung_idx) else {
            return;
        };

        let new_contact = LdElement::Contact {
            symbol: "Branch_Tag".to_string(),
            kind: ContactKind::NormallyOpen,
        };

        if let Some(idx) = elem_idx {
            wrap_in_new_branch(&mut rung.elements, path, idx, new_contact);
        } else if path.is_empty() {
            if rung.elements.is_empty() {
                rung.elements.push(new_contact);
            } else {
                wrap_in_new_branch(&mut rung.elements, &[], 0, new_contact);
            }
        } else {
            // Add a new branch path to the targeted branch
            let mut curr = &mut rung.elements;
            for (i, seg) in path.iter().enumerate() {
                if i == path.len() - 1 {
                    if let Some(LdElement::Branch { paths }) = curr.get_mut(seg.branch_idx) {
                        paths.push(vec![new_contact]);
                        break;
                    }
                } else if let Some(LdElement::Branch { paths }) = curr.get_mut(seg.branch_idx) {
                    if let Some(sub_path) = paths.get_mut(seg.path_idx) {
                        curr = sub_path;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
        }

        self.track_history();
        self.recompile_runtime();
        self.modified = true;
    }


    pub(crate) fn update_editors(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenFbdLibraryWindow => {
                if let Some(id) = self.fbd_library_window_id.take() {
                    iced::window::close(id)
                } else {
                    let (id, open_task) = iced::window::open(iced::window::Settings {
                        size: iced::Size::new(840.0, 580.0),
                        min_size: Some(iced::Size::new(540.0, 400.0)),
                        exit_on_close_request: false,
                        icon: crate::app_window_icon(),
                        ..Default::default()
                    });
                    self.fbd_library_window_id = Some(id);
                    open_task.map(|_| Message::None)
                }
            }
            Message::CloseFbdLibraryWindow => {
                if let Some(id) = self.fbd_library_window_id.take() {
                    iced::window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::FbdLibrarySearchChanged(query) => {
                self.fbd_library_search_query = query;
                Task::none()
            }
            Message::ToggleCustomFbdBuilder => {
                self.custom_fbd_builder_open = !self.custom_fbd_builder_open;
                if !self.custom_fbd_builder_open {
                    self.custom_fbd_editing_name = None;
                    self.custom_fbd_validation_error = None;
                } else if self.custom_fbd_editing_name.is_none() {
                    self.custom_fbd_name_input = String::new();
                    self.custom_fbd_desc_input = String::new();
                    self.custom_fbd_inputs_input = "IN1, IN2".to_string();
                    self.custom_fbd_outputs_input = "OUT".to_string();
                    self.custom_fbd_st_code_input =
                        "// Structured Text Logic\nOUT := IN1 AND IN2;".to_string();
                    self.custom_fbd_st_content = iced::widget::text_editor::Content::with_text(
                        &self.custom_fbd_st_code_input,
                    );
                    self.custom_fbd_validation_error = None;
                }
                Task::none()
            }
            Message::CustomFbdNameChanged(name) => {
                self.custom_fbd_name_input = name;
                Task::none()
            }
            Message::CustomFbdDescChanged(desc) => {
                self.custom_fbd_desc_input = desc;
                Task::none()
            }
            Message::CustomFbdInputsChanged(inputs) => {
                self.custom_fbd_inputs_input = inputs;
                Task::none()
            }
            Message::CustomFbdOutputsChanged(outputs) => {
                self.custom_fbd_outputs_input = outputs;
                Task::none()
            }
            Message::CustomFbdStCodeChanged(code) => {
                self.custom_fbd_st_code_input = code;
                self.custom_fbd_st_content =
                    iced::widget::text_editor::Content::with_text(&self.custom_fbd_st_code_input);
                let trimmed = self.custom_fbd_st_code_input.trim();
                if trimmed.is_empty() {
                    self.custom_fbd_validation_error = Some("ST logic cannot be empty".to_string());
                } else {
                    let pou_name = if self.custom_fbd_name_input.trim().is_empty() {
                        "CustomBlock"
                    } else {
                        self.custom_fbd_name_input.trim()
                    };
                    match ferrite_lang_st::parse_st_statements(
                        &self.custom_fbd_st_code_input,
                        pou_name,
                    ) {
                        Ok(_) => self.custom_fbd_validation_error = None,
                        Err(e) => self.custom_fbd_validation_error = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::CustomFbdStAction(action) => {
                self.custom_fbd_st_content.perform(action);
                self.custom_fbd_st_code_input = self.custom_fbd_st_content.text();
                let trimmed = self.custom_fbd_st_code_input.trim();
                if trimmed.is_empty() {
                    self.custom_fbd_validation_error = Some("ST logic cannot be empty".to_string());
                } else {
                    let pou_name = if self.custom_fbd_name_input.trim().is_empty() {
                        "CustomBlock"
                    } else {
                        self.custom_fbd_name_input.trim()
                    };
                    match ferrite_lang_st::parse_st_statements(
                        &self.custom_fbd_st_code_input,
                        pou_name,
                    ) {
                        Ok(_) => self.custom_fbd_validation_error = None,
                        Err(e) => self.custom_fbd_validation_error = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::SaveCustomFbdBlock => {
                let name = self.custom_fbd_name_input.trim().to_string();
                if name.is_empty()
                    || name.contains('.')
                    || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
                {
                    self.custom_fbd_validation_error = Some(
                        "Block name must be a valid identifier (alphanumeric/underscore)"
                            .to_string(),
                    );
                    return Task::none();
                }

                let trimmed_st = self.custom_fbd_st_code_input.trim();
                if trimmed_st.is_empty() {
                    self.custom_fbd_validation_error = Some("ST logic cannot be empty".to_string());
                    return Task::none();
                }

                if let Err(e) =
                    ferrite_lang_st::parse_st_statements(&self.custom_fbd_st_code_input, &name)
                {
                    self.custom_fbd_validation_error = Some(format!("Syntax error: {e}"));
                    return Task::none();
                }

                let input_pins: Vec<String> = self
                    .custom_fbd_inputs_input
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if input_pins.is_empty() {
                    self.custom_fbd_validation_error =
                        Some("At least one input pin is required".to_string());
                    return Task::none();
                }

                let output_pins: Vec<String> = self
                    .custom_fbd_outputs_input
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if output_pins.is_empty() {
                    self.custom_fbd_validation_error =
                        Some("At least one output pin is required".to_string());
                    return Task::none();
                }

                let def = ferrite_lang_fbd::CompositeFbDef {
                    name: name.clone(),
                    description: self.custom_fbd_desc_input.trim().to_string(),
                    input_pins,
                    output_pins,
                    st_code: Some(self.custom_fbd_st_code_input.clone()),
                    blocks: Vec::new(),
                };

                if let Some(ref target_name) = self.custom_fbd_editing_name {
                    if target_name != &name && self.global_custom_fbs.iter().any(|b| b.name == name)
                    {
                        self.custom_fbd_validation_error =
                            Some(format!("Block '{name}' already exists"));
                        return Task::none();
                    }
                    if let Some(pos) = self
                        .global_custom_fbs
                        .iter()
                        .position(|b| &b.name == target_name)
                    {
                        self.global_custom_fbs[pos] = def;
                    } else {
                        self.global_custom_fbs.push(def);
                    }
                } else {
                    if self.global_custom_fbs.iter().any(|b| b.name == name) {
                        self.custom_fbd_validation_error =
                            Some(format!("Block '{name}' already exists"));
                        return Task::none();
                    }
                    self.global_custom_fbs.push(def);
                }

                let lib = crate::custom_fbd_library::GlobalCustomFbdLibrary {
                    version: crate::custom_fbd_library::GLOBAL_CUSTOM_FBD_VERSION,
                    blocks: self.global_custom_fbs.clone(),
                };
                if let Err(e) = crate::custom_fbd_library::save_global_library(&lib) {
                    self.status_banner = format!("Failed to save custom FBD library: {e}");
                }

                self.custom_fbd_builder_open = false;
                self.custom_fbd_editing_name = None;
                self.custom_fbd_validation_error = None;
                Task::none()
            }
            Message::EditCustomFbdBlock(name) => {
                if let Some(block) = self.global_custom_fbs.iter().find(|b| b.name == name) {
                    self.custom_fbd_builder_open = true;
                    self.custom_fbd_editing_name = Some(block.name.clone());
                    self.custom_fbd_name_input = block.name.clone();
                    self.custom_fbd_desc_input = block.description.clone();
                    self.custom_fbd_inputs_input = block.input_pins.join(", ");
                    self.custom_fbd_outputs_input = block.output_pins.join(", ");
                    self.custom_fbd_st_code_input = block.st_code.clone().unwrap_or_default();
                    self.custom_fbd_st_content = iced::widget::text_editor::Content::with_text(
                        &self.custom_fbd_st_code_input,
                    );
                    self.custom_fbd_validation_error = None;
                }
                Task::none()
            }
            Message::DeleteCustomFbdBlock(name) => {
                self.global_custom_fbs.retain(|b| b.name != name);
                let lib = crate::custom_fbd_library::GlobalCustomFbdLibrary {
                    version: crate::custom_fbd_library::GLOBAL_CUSTOM_FBD_VERSION,
                    blocks: self.global_custom_fbs.clone(),
                };
                if let Err(e) = crate::custom_fbd_library::save_global_library(&lib) {
                    self.status_banner = format!("Failed to save custom FBD library: {e}");
                }
                if self.custom_fbd_editing_name.as_deref() == Some(&name) {
                    self.custom_fbd_builder_open = false;
                    self.custom_fbd_editing_name = None;
                    self.custom_fbd_validation_error = None;
                }
                Task::none()
            }
            Message::AddCustomFbdToCanvas(def) => {
                let target_pou = match &self.active_tab {
                    WorkspaceTab::Pou(name) => {
                        if matches!(self.project.pous.get(name), Some(PouSource::Fbd(_))) {
                            Some(name.clone())
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
                .or_else(|| {
                    self.project.pous.iter().find_map(|(name, src)| {
                        if matches!(src, PouSource::Fbd(_)) {
                            Some(name.clone())
                        } else {
                            None
                        }
                    })
                });

                if let Some(pou_name) = target_pou {
                    let next_pos = Some(self.fbd_next_block_position(&pou_name));
                    if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name) {
                        if let Some(pos) = fbd.composites.iter().position(|c| c.name == def.name) {
                            fbd.composites[pos] = def.clone();
                        } else {
                            fbd.composites.push(def.clone());
                        }

                        let mut inputs = HashMap::new();
                        for pin in &def.input_pins {
                            inputs.insert(
                                pin.clone(),
                                ferrite_lang_fbd::FbdInputSource::Value {
                                    expr: "FALSE".to_string(),
                                },
                            );
                        }

                        let mut next = 1;
                        while fbd
                            .blocks
                            .iter()
                            .any(|b| b.id == format!("{}_{next}", def.name))
                        {
                            next += 1;
                        }
                        let block_id = format!("{}_{next}", def.name);
                        fbd.blocks.push(ferrite_lang_fbd::FbdBlock {
                            id: block_id.clone(),
                            kind: ferrite_lang_fbd::FbdBlockKind::Composite {
                                type_name: def.name,
                            },
                            inputs,
                            outputs: HashMap::new(),
                            grid_pos: next_pos,
                        });
                        self.fbd_selected_block = Some(block_id);

                        self.track_history();
                        self.modified = true;
                        self.recompile_runtime();
                    }
                }
                Task::none()
            }
            Message::FbdBlockSelected(_pou_name, block_id) => {
                self.fbd_selected_block = block_id;
                Task::none()
            }
            Message::ScanCycleMsChanged(ms) => {
                self.project.manifest.scan_cycle_ms = ms;
                self.track_history();
                self.recompile_runtime();
                self.modified = self.is_dirty();
                Task::none()
            }
            Message::WatchdogUsChanged(us) => {
                self.project.manifest.watchdog_us = us;
                self.track_history();
                self.recompile_runtime();
                self.modified = self.is_dirty();
                Task::none()
            }
            Message::AddGlobalTag => {
                let n = self.project.global_tags.tags.len() + 1;
                self.project.global_tags.tags.push(TagEntry::new(
                    format!("New_Tag_{n}"),
                    IecType::Bool,
                    None,
                    IecValue::Bool(false),
                    self.ui_lang.tr("User variable", "Variable utilisateur"),
                ));
                self.track_history();
                self.recompile_runtime();
                self.modified = self.is_dirty();
                Task::none()
            }
            Message::RemoveGlobalTag(idx) => {
                if idx < self.project.global_tags.tags.len() {
                    self.project.global_tags.tags.remove(idx);
                    crate::editor_symbols::clear_all_symbol_buffers();
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::TagNameChanged(idx, name) => {
                if let Some(tag) = self.project.global_tags.tags.get_mut(idx) {
                    tag.name = name;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::TagTypeChanged(idx, ty) => {
                if let Some(tag) = self.project.global_tags.tags.get_mut(idx) {
                    tag.data_type = ty;
                    tag.initial_value = ty.default_value();
                    crate::editor_symbols::clear_symbol_buffer(&format!("tag.{idx}.init"));
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::TagAddressChanged(idx, addr_str) => {
                if let Some(tag) = self.project.global_tags.tags.get_mut(idx) {
                    if addr_str.trim().is_empty() {
                        tag.address = None;
                    } else if let Ok(parsed) = addr_str.trim().parse::<DirectAddress>() {
                        tag.address = Some(parsed);
                    }
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::TagInitialValueChanged(idx, init_str) => {
                if let Some(tag) = self.project.global_tags.tags.get_mut(idx)
                    && let Ok(v) = IecValue::parse_literal(&init_str, Some(tag.data_type))
                {
                    tag.initial_value = v;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::TagCommentChanged(idx, c) => {
                if let Some(tag) = self.project.global_tags.tags.get_mut(idx) {
                    tag.comment = c;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::AddFbInstance(kind) => {
                let n = self.project.fb_instances.instances.len() + 1;
                let name = if kind.is_corrector() {
                    format!("PID_{n}")
                } else {
                    format!("Timer_{n}")
                };
                self.project
                    .fb_instances
                    .instances
                    .push(FbInstance::new(name, kind));
                self.track_history();
                self.recompile_runtime();
                self.modified = self.is_dirty();
                Task::none()
            }
            Message::RemoveFbInstance(idx) => {
                if idx < self.project.fb_instances.instances.len() {
                    self.project.fb_instances.instances.remove(idx);
                    crate::editor_symbols::clear_all_symbol_buffers();
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbNameChanged(idx, name) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.name = name;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbKindChanged(idx, kind) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.kind = kind;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbGainChanged(idx, kp) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.kp = kp;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbTiChanged(idx, ti) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.ti_s = ti;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbTdChanged(idx, td) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.td_s = td;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbPtChanged(idx, pt) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.pt_ms = pt;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::FbPvChanged(idx, pv) => {
                if let Some(fb) = self.project.fb_instances.instances.get_mut(idx) {
                    fb.pv = pv;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = self.is_dirty();
                }
                Task::none()
            }
            Message::CommitSymbolBuffer(key) => {
                crate::editor_symbols::clear_symbol_buffer(&key);
                Task::none()
            }
            Message::StEditorAction(name, action) => {
                let is_edit = matches!(action, text_editor::Action::Edit(_));
                let new_src = if let Some(content) = self.st_contents.get_mut(&name) {
                    content.perform(action);
                    if !is_edit {
                        return Task::none();
                    }
                    Some(content.text())
                } else {
                    None
                };
                if let Some(new_src) = new_src {
                    let now = Instant::now();
                    let can_coalesce = self
                        .last_edit_time
                        .is_some_and(|t| now.duration_since(t) < HISTORY_COALESCE)
                        && self
                            .st_coalesced_pou
                            .as_deref()
                            .is_none_or(|prev| prev == name);
                    if !can_coalesce {
                        self.flush_st_coalesced_history();
                    }
                    if let Some(PouSource::St(st_prog)) = self.project.pous.get_mut(&name) {
                        st_prog.source = new_src.clone();
                        if let Ok(stmts) = parse_st_statements(&new_src, &name) {
                            st_prog.statements = stmts;
                        }
                        if can_coalesce {
                            self.st_coalesced_pou = Some(name);
                            self.redo_stack.clear();
                            self.last_edit_time = Some(now);
                        } else {
                            self.track_history();
                        }
                        self.modified = true;
                    }
                }
                Task::none()
            }
            Message::StJumpToLine(name, target_line) => {
                if let Some(content) = self.st_contents.get_mut(&name) {
                    let total_lines = content.line_count().max(1);
                    let target_line = target_line.min(total_lines.saturating_sub(1));
                    let (cur_line, _) = content.cursor_position();
                    if target_line > cur_line {
                        for _ in 0..(target_line - cur_line) {
                            content.perform(text_editor::Action::Move(text_editor::Motion::Down));
                        }
                    } else if target_line < cur_line {
                        for _ in 0..(cur_line - target_line) {
                            content.perform(text_editor::Action::Move(text_editor::Motion::Up));
                        }
                    }
                    content.perform(text_editor::Action::Move(text_editor::Motion::Home));

                    let rel_y = if total_lines > 1 {
                        target_line as f32 / (total_lines - 1) as f32
                    } else {
                        0.0
                    };
                    return scrollable::snap_to(
                        scrollable::Id::new("st_editor_scrollable"),
                        scrollable::RelativeOffset { x: 0.0, y: rel_y },
                    );
                }
                Task::none()
            }
            Message::LdAddRung(pou_name) => {
                let contact_sym = self
                    .project
                    .global_tags
                    .tags
                    .iter()
                    .find(|t| t.name == "Start_Button" && t.data_type == IecType::Bool)
                    .or_else(|| {
                        self.project
                            .global_tags
                            .tags
                            .iter()
                            .find(|t| t.data_type == IecType::Bool)
                    })
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| "%IX0.0".to_string());
                let coil_sym = self
                    .project
                    .global_tags
                    .tags
                    .iter()
                    .find(|t| {
                        t.data_type == IecType::Bool
                            && t.address.is_none_or(|a| a.area != MemoryArea::Input)
                    })
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| "%MX0.0".to_string());
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name) {
                    let mut next = ld.rungs.len() + 1;
                    while ld.rungs.iter().any(|r| r.id == format!("Rung_{next}")) {
                        next += 1;
                    }
                    ld.rungs.push(LdRung {
                        id: format!("Rung_{next}"),
                        comment: String::new(),
                        elements: vec![LdElement::Contact {
                            symbol: contact_sym,
                            kind: ContactKind::NormallyOpen,
                        }],
                        coils: vec![LdCoil {
                            symbol: coil_sym,
                            kind: CoilKind::Normal,
                        }],
                    });
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdRemoveRung(pou_name, r_idx) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && r_idx < ld.rungs.len()
                {
                    ld.rungs.remove(r_idx);
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdRungNameChanged(pou_name, r_idx, name) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                {
                    rung.id = name;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdRungCommentChanged(pou_name, r_idx, c) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                {
                    rung.comment = c;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdAddContact(pou_name, r_idx) => {
                self.perform_ld_add_contact(
                    &pou_name,
                    r_idx,
                    "Sensor_1".to_string(),
                    ContactKind::NormallyOpen,
                );
                Task::none()
            }
            Message::LdAddContactWithKind(pou_name, r_idx, kind) => {
                let sym = match kind {
                    ContactKind::NormallyOpen => "Sensor_1".to_string(),
                    ContactKind::NormallyClosed => "High_Temp_Alarm".to_string(),
                    ContactKind::RisingEdge => "Start_Button".to_string(),
                    ContactKind::FallingEdge => "Stop_Button".to_string(),
                };
                self.perform_ld_add_contact(&pou_name, r_idx, sym, kind);
                Task::none()
            }
            Message::LdAddCompare(pou_name, r_idx) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                {
                    let new_elem = LdElement::Compare {
                        op: LdCompareOp::Ge,
                        left: "Tank_Level".to_string(),
                        right: "50.0".to_string(),
                    };
                    let idx = rung.elements.len();
                    rung.elements.push(new_elem);
                    let key = LdElementKey::Contact {
                        rung: r_idx,
                        branch_path: Vec::new(),
                        index: idx,
                    };
                    self.ld_selected = Some((pou_name, key.clone()));
                    self.ld_selected_elements = vec![key];
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdAddMathMove(pou_name, r_idx) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                {
                    let new_elem = LdElement::MathMove {
                        op: LdMathOp::Add,
                        input1: "Tank_Level".to_string(),
                        input2: Some("1.0".to_string()),
                        dest: "Tank_Level".to_string(),
                    };
                    let idx = rung.elements.len();
                    rung.elements.push(new_elem);
                    let key = LdElementKey::Contact {
                        rung: r_idx,
                        branch_path: Vec::new(),
                        index: idx,
                    };
                    self.ld_selected = Some((pou_name, key.clone()));
                    self.ld_selected_elements = vec![key];
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdCompareChanged(
                pou_name,
                r_idx,
                branch_path,
                e_idx,
                new_op,
                new_left,
                new_right,
            ) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && let Some(LdElement::Compare { op, left, right }) =
                        lookup_element_mut(&mut rung.elements, &branch_path, e_idx)
                {
                    *op = new_op;
                    *left = new_left;
                    *right = new_right;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdMathMoveChanged(
                pou_name,
                r_idx,
                branch_path,
                e_idx,
                new_op,
                new_in1,
                new_in2,
                new_dest,
            ) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && let Some(LdElement::MathMove {
                        op,
                        input1,
                        input2,
                        dest,
                    }) = lookup_element_mut(&mut rung.elements, &branch_path, e_idx)
                {
                    *op = new_op;
                    *input1 = new_in1;
                    *input2 = if new_op == LdMathOp::Move {
                        None
                    } else {
                        Some(new_in2)
                    };
                    *dest = new_dest;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdRemoveContact(pou_name, r_idx, e_idx) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && e_idx < rung.elements.len()
                {
                    rung.elements.remove(e_idx);
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdContactSymbolChanged(pou_name, r_idx, branch_path, e_idx, s) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && let Some(LdElement::Contact { symbol, .. }) =
                        lookup_element_mut(&mut rung.elements, &branch_path, e_idx)
                {
                    *symbol = s;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdContactKindChanged(pou_name, r_idx, branch_path, e_idx, k) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && let Some(LdElement::Contact { kind, .. }) =
                        lookup_element_mut(&mut rung.elements, &branch_path, e_idx)
                {
                    *kind = k;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdAddCoil(pou_name, r_idx) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                {
                    rung.coils.push(LdCoil {
                        symbol: "Output_1".to_string(),
                        kind: CoilKind::Normal,
                    });
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdAddCoilWithKind(pou_name, r_idx, kind) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                {
                    rung.coils.push(LdCoil {
                        symbol: "Permissive_OK".to_string(),
                        kind,
                    });
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdRemoveCoil(pou_name, r_idx, c_idx) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && c_idx < rung.coils.len()
                {
                    rung.coils.remove(c_idx);
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdCoilSymbolChanged(pou_name, r_idx, c_idx, s) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && let Some(coil) = rung.coils.get_mut(c_idx)
                {
                    coil.symbol = s;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdCoilKindChanged(pou_name, r_idx, c_idx, k) => {
                if let Some(PouSource::Ld(ld)) = self.project.pous.get_mut(&pou_name)
                    && let Some(rung) = ld.rungs.get_mut(r_idx)
                    && let Some(coil) = rung.coils.get_mut(c_idx)
                {
                    coil.kind = k;
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::LdSelectElement(pou_name, key) => {
                self.ld_selected = key.as_ref().map(|k| (pou_name, k.clone()));
                self.ld_selected_elements = key.map(|k| vec![k]).unwrap_or_default();
                Task::none()
            }
            Message::LdSelectElements(pou_name, keys) => {
                if keys.len() == 1 {
                    self.ld_selected = Some((pou_name, keys[0].clone()));
                } else {
                    self.ld_selected = None;
                }
                self.ld_selected_elements = keys;
                Task::none()
            }
            Message::LdCanvasPanChanged(pou_name, pan) => {
                self.ld_canvas_pan.insert(pou_name, pan);
                Task::none()
            }
            Message::LdCanvasZoomChanged(pou_name, zoom, pan) => {
                self.ld_canvas_zoom.insert(pou_name.clone(), zoom);
                self.ld_canvas_pan.insert(pou_name, pan);
                Task::none()
            }
            Message::LdRequestDeleteSelected(pou_name) => {
                let target_pou = if pou_name.is_empty() {
                    if let WorkspaceTab::Pou(ref p) = self.active_tab {
                        p.clone()
                    } else {
                        return Task::none();
                    }
                } else {
                    pou_name
                };

                let mut elements = self.ld_selected_elements.clone();
                if elements.is_empty()
                    && let Some((ref p, ref k)) = self.ld_selected
                    && p == &target_pou
                {
                    elements.push(k.clone());
                }
                if elements.is_empty() {
                    return Task::none();
                }
                self.perform_ld_delete(&target_pou, &elements);
                Task::none()
            }
            Message::LdMoveElements(pou_name, keys, target) => {
                self.perform_ld_move(&pou_name, &keys, target);
                Task::none()
            }
            Message::LdAddParallelBranch(pou_name, rung_idx, path, elem_idx) => {
                self.perform_ld_add_parallel_branch(&pou_name, rung_idx, &path, elem_idx);
                Task::none()
            }
            Message::SfcAddStep(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let next = sfc
                        .steps
                        .iter()
                        .filter_map(|s| s.id.trim_start_matches(['X', 'x']).parse::<usize>().ok())
                        .max()
                        .unwrap_or(0)
                        + 1;
                    let step_id = format!("{next}");
                    let step_name = format!("Step_{next}");

                    let pos = if let Some((ref p, ref key)) = self.sfc_selected
                        && p == &pou_name
                    {
                        match key {
                            crate::canvas_sfc::SfcElementKey::Step(sid) => sfc
                                .steps
                                .iter()
                                .find(|s| &s.id == sid)
                                .and_then(|s| s.grid_pos)
                                .map(|(sx, sy)| (sx, sy + 160)),
                            crate::canvas_sfc::SfcElementKey::Transition(tid) => sfc
                                .transitions
                                .iter()
                                .find(|t| &t.id == tid)
                                .and_then(|t| t.grid_pos)
                                .map(|(tx, ty)| ((tx - 50).max(60), ty + 80)),
                        }
                    } else {
                        None
                    };

                    let grid_pos = pos.or_else(|| {
                        let lowest_y = sfc
                            .steps
                            .iter()
                            .filter_map(|s| s.grid_pos.map(|(_, y)| y + 60))
                            .chain(
                                sfc.transitions
                                    .iter()
                                    .filter_map(|t| t.grid_pos.map(|(_, y)| y + 20)),
                            )
                            .max();
                        let base_x = sfc
                            .steps
                            .first()
                            .and_then(|s| s.grid_pos.map(|(x, _)| x))
                            .unwrap_or(60);
                        Some((base_x, lowest_y.map(|y| y + 40).unwrap_or(40)))
                    });

                    // If a step was selected, insert an intermediate transition between them
                    if let Some((ref p, crate::canvas_sfc::SfcElementKey::Step(ref sid))) =
                        self.sfc_selected
                        && p == &pou_name
                    {
                        let trans_id = format!("T{}", sfc_next_transition_num(sfc));
                        let (sx, sy) = sfc
                            .steps
                            .iter()
                            .find(|s| &s.id == sid)
                            .and_then(|s| s.grid_pos)
                            .unwrap_or((60, 40));
                        sfc.transitions.push(SfcTransition {
                            id: trans_id,
                            from_steps: vec![sid.clone()],
                            to_steps: vec![step_id.clone()],
                            receptivity: "TRUE".to_string(),
                            convergence: Default::default(),
                            divergence: Default::default(),
                            grid_pos: Some((sx + 50, sy + 80)),
                        });
                    } else if let Some((
                        ref p,
                        crate::canvas_sfc::SfcElementKey::Transition(ref tid),
                    )) = self.sfc_selected
                        && p == &pou_name
                        && let Some(tr) = sfc.transitions.iter_mut().find(|t| &t.id == tid)
                        && !tr.to_steps.contains(&step_id)
                    {
                        tr.to_steps.push(step_id.clone());
                    }

                    sfc.steps.push(SfcStep {
                        id: step_id,
                        name: step_name,
                        kind: StepKind::Normal,
                        actions: Vec::new(),
                        grid_pos,
                        ..Default::default()
                    });
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcRemoveStep(pou_name, s_idx) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && s_idx < sfc.steps.len()
                {
                    sfc.steps.remove(s_idx);
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcStepNameChanged(pou_name, s_idx, name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                {
                    step.name = name;
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcStepKindChanged(pou_name, s_idx, kind) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                {
                    step.kind = kind;
                    if kind == StepKind::Macro && step.macro_sfc.is_none() {
                        step.macro_sfc = Some(Box::new(ferrite_lang_sfc::SfcProgram {
                            name: format!("{}_{}", pou_name, step.id),
                            comment: format!("Macro step {} sub-sequence", step.id),
                            steps: vec![
                                SfcStep {
                                    id: "SM_IN".to_string(),
                                    name: "SM_IN".to_string(),
                                    kind: StepKind::Initial,
                                    actions: Vec::new(),
                                    grid_pos: Some((60, 40)),
                                    ..Default::default()
                                },
                                SfcStep {
                                    id: "SM_OUT".to_string(),
                                    name: "SM_OUT".to_string(),
                                    kind: StepKind::Normal,
                                    actions: Vec::new(),
                                    grid_pos: Some((60, 200)),
                                    ..Default::default()
                                },
                            ],
                            transitions: vec![SfcTransition {
                                id: "T_M1".to_string(),
                                from_steps: vec!["SM_IN".to_string()],
                                to_steps: vec!["SM_OUT".to_string()],
                                receptivity: "TRUE".to_string(),
                                grid_pos: Some((110, 120)),
                                ..Default::default()
                            }],
                        }));
                    }
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcEnterMacro(pou_name, step_id) => {
                self.sfc_drill_down_path
                    .entry(pou_name)
                    .or_default()
                    .push(step_id);
                self.sfc_selected = None;
                self.sfc_selected_elements.clear();
                Task::none()
            }
            Message::SfcExitMacro(pou_name) => {
                if let Some(stack) = self.sfc_drill_down_path.get_mut(&pou_name) {
                    stack.pop();
                }
                self.sfc_selected = None;
                self.sfc_selected_elements.clear();
                Task::none()
            }
            Message::SfcAddAction(pou_name, s_idx) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                {
                    step.actions.push(SfcAction {
                        qualifier: ActionQualifier::N,
                        target: "Motor_Run".to_string(),
                        duration: None,
                    });
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcRemoveAction(pou_name, s_idx, a_idx) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                    && a_idx < step.actions.len()
                {
                    step.actions.remove(a_idx);
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcActionQualifierChanged(pou_name, s_idx, a_idx, q) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                    && let Some(act) = step.actions.get_mut(a_idx)
                {
                    act.qualifier = q;
                    if matches!(q, ActionQualifier::L | ActionQualifier::D)
                        && act.duration.is_none()
                    {
                        act.duration = Some("T#2s".to_string());
                    }
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcActionTargetChanged(pou_name, s_idx, a_idx, t) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                    && let Some(act) = step.actions.get_mut(a_idx)
                {
                    act.target = t;
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcActionDurationChanged(pou_name, s_idx, a_idx, d) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(step) = sfc.steps.get_mut(s_idx)
                    && let Some(act) = step.actions.get_mut(a_idx)
                {
                    act.duration = Some(d);
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcAddTransition(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let next = sfc_next_transition_num(sfc);
                    let trans_id = format!("T{next}");

                    let (pos, from_steps) = if let Some((ref p, ref key)) = self.sfc_selected
                        && p == &pou_name
                    {
                        match key {
                            crate::canvas_sfc::SfcElementKey::Step(sid) => {
                                let step_pos = sfc
                                    .steps
                                    .iter()
                                    .find(|s| &s.id == sid)
                                    .and_then(|s| s.grid_pos);
                                let p = step_pos.map(|(sx, sy)| (sx + 50, sy + 100));
                                (p, vec![sid.clone()])
                            }
                            crate::canvas_sfc::SfcElementKey::Transition(tid) => {
                                let (tx, ty) = sfc
                                    .transitions
                                    .iter()
                                    .find(|t| &t.id == tid)
                                    .and_then(|t| t.grid_pos)
                                    .unwrap_or((110, 140));
                                let next_step = sfc_next_step_num(sfc);
                                let inter_step_id = format!("X{next_step}");
                                let inter_step_name = format!("Step_{next_step}");
                                if let Some(tr) = sfc.transitions.iter_mut().find(|t| &t.id == tid)
                                    && !tr.to_steps.contains(&inter_step_id)
                                {
                                    tr.to_steps.push(inter_step_id.clone());
                                }
                                sfc.steps.push(SfcStep {
                                    id: inter_step_id.clone(),
                                    name: inter_step_name,
                                    kind: StepKind::Normal,
                                    actions: Vec::new(),
                                    grid_pos: Some(((tx - 50).max(60), ty + 80)),
                                    ..Default::default()
                                });
                                (Some((tx, ty + 180)), vec![inter_step_id])
                            }
                        }
                    } else {
                        (None, Vec::new())
                    };

                    let grid_pos = pos.or_else(|| {
                        let lowest_y = sfc
                            .steps
                            .iter()
                            .filter_map(|s| s.grid_pos.map(|(_, y)| y + 60))
                            .chain(
                                sfc.transitions
                                    .iter()
                                    .filter_map(|t| t.grid_pos.map(|(_, y)| y + 20)),
                            )
                            .max();
                        let base_x = sfc
                            .transitions
                            .first()
                            .and_then(|t| t.grid_pos.map(|(x, _)| x))
                            .unwrap_or(110);
                        Some((base_x, lowest_y.map(|y| y + 40).unwrap_or(140)))
                    });

                    sfc.transitions.push(SfcTransition {
                        id: trans_id,
                        from_steps,
                        to_steps: Vec::new(),
                        receptivity: "TRUE".to_string(),
                        convergence: Default::default(),
                        divergence: Default::default(),
                        grid_pos,
                    });
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcRemoveTransition(pou_name, t_idx) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && t_idx < sfc.transitions.len()
                {
                    sfc.transitions.remove(t_idx);
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcTransitionReceptivityChanged(pou_name, t_idx, r) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.get_mut(t_idx)
                {
                    tr.receptivity = r;
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcTransitionFromChanged(pou_name, t_idx, s) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.get_mut(t_idx)
                {
                    tr.from_steps = s
                        .split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect();
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcTransitionToChanged(pou_name, t_idx, s) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.get_mut(t_idx)
                {
                    tr.to_steps = s
                        .split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect();
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcTransitionConvergenceChanged(pou_name, t_idx, conv) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.get_mut(t_idx)
                {
                    tr.convergence = conv;
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcTransitionDivergenceChanged(pou_name, t_idx, div) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.get_mut(t_idx)
                {
                    tr.divergence = div;
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcAddAndDivergence(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let next_t = sfc_next_transition_num(sfc);
                    let trans_id = format!("T{next_t}_AndDiv");

                    let mut from_steps = Vec::new();
                    let mut to_steps = Vec::new();
                    let mut pos = None;

                    let selected_steps: Vec<String> = self
                        .sfc_selected_elements
                        .iter()
                        .filter_map(|e| {
                            if let crate::canvas_sfc::SfcElementKey::Step(id) = e {
                                Some(id.clone())
                            } else {
                                None
                            }
                        })
                        .collect();

                    if selected_steps.len() >= 2 {
                        to_steps = selected_steps.clone();
                        let step_positions: Vec<(i32, i32)> = sfc
                            .steps
                            .iter()
                            .filter(|s| selected_steps.contains(&s.id))
                            .filter_map(|s| s.grid_pos)
                            .collect();
                        if !step_positions.is_empty() {
                            let avg_x = step_positions.iter().map(|(x, _)| x).sum::<i32>()
                                / step_positions.len() as i32;
                            let min_y = step_positions.iter().map(|(_, y)| *y).min().unwrap_or(140);
                            pos = Some((avg_x + 50, (min_y - 80).max(40)));
                        }
                    } else if let Some((ref p, crate::canvas_sfc::SfcElementKey::Step(ref sid))) =
                        self.sfc_selected
                        && p == &pou_name
                    {
                        from_steps.push(sid.clone());
                        if let Some(s) = sfc.steps.iter().find(|s| &s.id == sid)
                            && let Some((sx, sy)) = s.grid_pos
                        {
                            pos = Some((sx + 50, sy + 100));
                        }
                    }

                    let grid_pos = pos.or_else(|| {
                        let lowest_y = sfc
                            .steps
                            .iter()
                            .filter_map(|s| s.grid_pos.map(|(_, y)| y + 60))
                            .chain(
                                sfc.transitions
                                    .iter()
                                    .filter_map(|t| t.grid_pos.map(|(_, y)| y + 20)),
                            )
                            .max();
                        let base_x = sfc
                            .transitions
                            .first()
                            .and_then(|t| t.grid_pos.map(|(x, _)| x))
                            .unwrap_or(110);
                        Some((base_x, lowest_y.map(|y| y + 40).unwrap_or(140)))
                    });

                    sfc.transitions.push(SfcTransition {
                        id: trans_id,
                        from_steps,
                        to_steps,
                        receptivity: "TRUE".to_string(),
                        convergence: ConvergenceKind::And,
                        divergence: DivergenceKind::And,
                        grid_pos,
                    });
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::SfcAddAndConvergence(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let next_t = sfc_next_transition_num(sfc);
                    let trans_id = format!("T{next_t}_AndConv");

                    let mut from_steps = Vec::new();
                    let mut pos = None;

                    let selected_steps: Vec<String> = self
                        .sfc_selected_elements
                        .iter()
                        .filter_map(|e| {
                            if let crate::canvas_sfc::SfcElementKey::Step(id) = e {
                                Some(id.clone())
                            } else {
                                None
                            }
                        })
                        .collect();

                    if selected_steps.len() >= 2 {
                        from_steps = selected_steps.clone();
                        let step_positions: Vec<(i32, i32)> = sfc
                            .steps
                            .iter()
                            .filter(|s| selected_steps.contains(&s.id))
                            .filter_map(|s| s.grid_pos)
                            .collect();
                        if !step_positions.is_empty() {
                            let avg_x = step_positions.iter().map(|(x, _)| x).sum::<i32>()
                                / step_positions.len() as i32;
                            let max_y = step_positions.iter().map(|(_, y)| *y).max().unwrap_or(100);
                            pos = Some((avg_x + 50, max_y + 100));
                        }
                    } else if let Some((ref p, crate::canvas_sfc::SfcElementKey::Step(ref sid))) =
                        self.sfc_selected
                        && p == &pou_name
                    {
                        from_steps.push(sid.clone());
                        if let Some(s) = sfc.steps.iter().find(|s| &s.id == sid)
                            && let Some((sx, sy)) = s.grid_pos
                        {
                            pos = Some((sx + 50, sy + 100));
                        }
                    }

                    let grid_pos = pos.or_else(|| {
                        let lowest_y = sfc
                            .steps
                            .iter()
                            .filter_map(|s| s.grid_pos.map(|(_, y)| y + 60))
                            .chain(
                                sfc.transitions
                                    .iter()
                                    .filter_map(|t| t.grid_pos.map(|(_, y)| y + 20)),
                            )
                            .max();
                        let base_x = sfc
                            .transitions
                            .first()
                            .and_then(|t| t.grid_pos.map(|(x, _)| x))
                            .unwrap_or(110);
                        Some((base_x, lowest_y.map(|y| y + 40).unwrap_or(140)))
                    });

                    sfc.transitions.push(SfcTransition {
                        id: trans_id,
                        from_steps,
                        to_steps: Vec::new(),
                        receptivity: "TRUE".to_string(),
                        convergence: ConvergenceKind::And,
                        divergence: DivergenceKind::And,
                        grid_pos,
                    });
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::SfcAddOrDivergence(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let selected_steps: Vec<String> = self
                        .sfc_selected_elements
                        .iter()
                        .filter_map(|e| {
                            if let crate::canvas_sfc::SfcElementKey::Step(id) = e {
                                Some(id.clone())
                            } else {
                                None
                            }
                        })
                        .collect();

                    let from_step =
                        if let Some((ref p, crate::canvas_sfc::SfcElementKey::Step(ref sid))) =
                            self.sfc_selected
                            && p == &pou_name
                            && !selected_steps.contains(sid)
                        {
                            Some(sid.clone())
                        } else {
                            None
                        };

                    if selected_steps.len() >= 2 {
                        // In IEC 60848: OR divergence requires an independent transition on each branch
                        let base_t = sfc_next_transition_num(sfc);
                        for (idx, target_id) in selected_steps.iter().enumerate() {
                            let trans_id = format!("T{}_Or_{target_id}", base_t + idx);
                            let s_pos = sfc
                                .steps
                                .iter()
                                .find(|s| &s.id == target_id)
                                .and_then(|s| s.grid_pos);
                            let grid_pos = s_pos.map(|(sx, sy)| (sx + 50, (sy - 80).max(40)));
                            sfc.transitions.push(SfcTransition {
                                id: trans_id,
                                from_steps: from_step
                                    .as_ref()
                                    .map(|s| vec![s.clone()])
                                    .unwrap_or_default(),
                                to_steps: vec![target_id.clone()],
                                receptivity: format!("Branch{}_Cond", idx + 1),
                                convergence: ConvergenceKind::And,
                                divergence: DivergenceKind::Or,
                                grid_pos,
                            });
                        }
                    } else {
                        // Create 2 alternative branch transitions originating from the selected source step (or default)
                        let source_id = from_step.or_else(|| selected_steps.first().cloned());
                        let source_pos = source_id.as_ref().and_then(|sid| {
                            sfc.steps
                                .iter()
                                .find(|s| &s.id == sid)
                                .and_then(|s| s.grid_pos)
                        });
                        let base_t = sfc_next_transition_num(sfc);
                        for i in 1..=2 {
                            let trans_id = format!("T{}_Or{i}", base_t + i - 1);
                            let offset = ((i - 1) * 120) as i32;
                            let grid_pos = source_pos.map(|(sx, sy)| (sx + offset, sy + 100));
                            sfc.transitions.push(SfcTransition {
                                id: trans_id,
                                from_steps: source_id
                                    .as_ref()
                                    .map(|s| vec![s.clone()])
                                    .unwrap_or_default(),
                                to_steps: Vec::new(),
                                receptivity: format!("Branch{i}_Cond"),
                                convergence: ConvergenceKind::And,
                                divergence: DivergenceKind::Or,
                                grid_pos,
                            });
                        }
                    }
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::SfcAddOrConvergence(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let selected_steps: Vec<String> = self
                        .sfc_selected_elements
                        .iter()
                        .filter_map(|e| {
                            if let crate::canvas_sfc::SfcElementKey::Step(id) = e {
                                Some(id.clone())
                            } else {
                                None
                            }
                        })
                        .collect();

                    let mut source_steps: Vec<String> = Vec::new();
                    let mut created_steps: Vec<SfcStep> = Vec::new();

                    let mut next_s = sfc
                        .steps
                        .iter()
                        .filter_map(|s| s.id.trim_start_matches(['X', 'x']).parse::<usize>().ok())
                        .max()
                        .unwrap_or(0)
                        + 1;
                    while sfc.steps.iter().any(|s| s.id == format!("{next_s}")) {
                        next_s += 1;
                    }

                    let base_t = sfc
                        .transitions
                        .iter()
                        .filter_map(|t| {
                            t.id.trim_start_matches(['T', 't'])
                                .split('_')
                                .next()
                                .and_then(|p| p.parse::<usize>().ok())
                        })
                        .max()
                        .unwrap_or(0)
                        + 1;

                    let (dest_id, dest_name, dest_pos) = if selected_steps.len() >= 2 {
                        source_steps = selected_steps.clone();
                        let step_positions: Vec<(i32, i32)> = sfc
                            .steps
                            .iter()
                            .filter(|s| selected_steps.contains(&s.id))
                            .filter_map(|s| s.grid_pos)
                            .collect();
                        let (avg_x, max_y) = if !step_positions.is_empty() {
                            let avg = step_positions.iter().map(|(x, _)| x).sum::<i32>()
                                / step_positions.len() as i32;
                            let max = step_positions.iter().map(|(_, y)| *y).max().unwrap_or(100);
                            (avg, max)
                        } else {
                            (160, 100)
                        };
                        let id = format!("{next_s}");
                        let name = format!("Step_{next_s}");
                        (id, name, (avg_x, max_y + 160))
                    } else if let Some(sid) = selected_steps.first().cloned().or_else(|| {
                        if let Some((ref p, crate::canvas_sfc::SfcElementKey::Step(ref sid))) =
                            self.sfc_selected
                            && p == &pou_name
                        {
                            Some(sid.clone())
                        } else {
                            None
                        }
                    }) {
                        // 1 source step selected: create a 2nd parallel branch step and a common target step
                        source_steps.push(sid.clone());
                        let s1_pos = sfc
                            .steps
                            .iter()
                            .find(|s| s.id == sid)
                            .and_then(|s| s.grid_pos)
                            .unwrap_or((100, 100));
                        let s2_id = format!("{next_s}");
                        let s2_name = format!("Step_{next_s}");
                        next_s += 1;
                        let s2_pos = (s1_pos.0 + 160, s1_pos.1);
                        created_steps.push(SfcStep {
                            id: s2_id.clone(),
                            name: s2_name,
                            kind: StepKind::Normal,
                            actions: vec![],
                            grid_pos: Some(s2_pos),
                            ..Default::default()
                        });
                        source_steps.push(s2_id);

                        let dest_id = format!("{next_s}");
                        let dest_name = format!("Step_{next_s}");
                        (dest_id, dest_name, (s1_pos.0 + 80, s1_pos.1 + 160))
                    } else {
                        // 0 steps selected: create 2 starter branch steps and 1 destination step
                        let base_y = sfc
                            .steps
                            .iter()
                            .filter_map(|s| s.grid_pos.map(|(_, y)| y + 60))
                            .chain(
                                sfc.transitions
                                    .iter()
                                    .filter_map(|t| t.grid_pos.map(|(_, y)| y + 20)),
                            )
                            .max()
                            .unwrap_or(60);
                        let base_x = 100;
                        let s1_id = format!("{next_s}");
                        let s1_name = format!("Step_{next_s}");
                        next_s += 1;
                        let s2_id = format!("{next_s}");
                        let s2_name = format!("Step_{next_s}");
                        next_s += 1;
                        created_steps.push(SfcStep {
                            id: s1_id.clone(),
                            name: s1_name,
                            kind: StepKind::Normal,
                            actions: vec![],
                            grid_pos: Some((base_x, base_y + 40)),
                            ..Default::default()
                        });
                        created_steps.push(SfcStep {
                            id: s2_id.clone(),
                            name: s2_name,
                            kind: StepKind::Normal,
                            actions: vec![],
                            grid_pos: Some((base_x + 160, base_y + 40)),
                            ..Default::default()
                        });
                        source_steps.push(s1_id);
                        source_steps.push(s2_id);

                        let dest_id = format!("{next_s}");
                        let dest_name = format!("Step_{next_s}");
                        (dest_id, dest_name, (base_x + 80, base_y + 200))
                    };

                    created_steps.push(SfcStep {
                        id: dest_id.clone(),
                        name: dest_name,
                        kind: StepKind::Normal,
                        actions: vec![],
                        grid_pos: Some(dest_pos),
                        ..Default::default()
                    });

                    // For each source step, create an individual transition converging into dest_step
                    let mut created_transitions = Vec::new();
                    for (idx, src_id) in source_steps.iter().enumerate() {
                        let trans_id = format!("T{}_Conv_{src_id}", base_t + idx);
                        let s_pos = sfc
                            .steps
                            .iter()
                            .chain(created_steps.iter())
                            .find(|s| &s.id == src_id)
                            .and_then(|s| s.grid_pos)
                            .unwrap_or((dest_pos.0 + (idx as i32 - 1) * 80, dest_pos.1 - 80));
                        let t_pos = (s_pos.0 + 50, (s_pos.1 + 80).min(dest_pos.1 - 40));

                        created_transitions.push(SfcTransition {
                            id: trans_id,
                            from_steps: vec![src_id.clone()],
                            to_steps: vec![dest_id.clone()],
                            receptivity: format!("Branch{}_Done", idx + 1),
                            convergence: ConvergenceKind::And,
                            divergence: DivergenceKind::And,
                            grid_pos: Some(t_pos),
                        });
                    }

                    sfc.steps.extend(created_steps);
                    sfc.transitions.extend(created_transitions);

                    self.sfc_selected = Some((
                        pou_name.clone(),
                        crate::canvas_sfc::SfcElementKey::Step(dest_id.clone()),
                    ));
                    self.sfc_selected_elements =
                        vec![crate::canvas_sfc::SfcElementKey::Step(dest_id)];

                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::SfcSelectElement(pou_name, key) => {
                self.sfc_selected = key.as_ref().map(|k| (pou_name, k.clone()));
                self.sfc_selected_elements = key.map(|k| vec![k]).unwrap_or_default();
                Task::none()
            }
            Message::SfcSelectElements(pou_name, keys) => {
                if keys.len() == 1 {
                    self.sfc_selected = Some((pou_name, keys[0].clone()));
                } else {
                    self.sfc_selected = None;
                }
                self.sfc_selected_elements = keys;
                Task::none()
            }
            Message::SfcRequestDeleteSelected(pou_name) => {
                let target_pou = if pou_name.is_empty() {
                    if let WorkspaceTab::Pou(ref p) = self.active_tab {
                        p.clone()
                    } else {
                        return Task::none();
                    }
                } else {
                    pou_name
                };

                let mut elements = self.sfc_selected_elements.clone();
                if elements.is_empty()
                    && let Some((ref p, ref k)) = self.sfc_selected
                    && p == &target_pou
                {
                    elements.push(k.clone());
                }

                if elements.len() > 1 {
                    self.sfc_delete_modal = Some((target_pou, elements));
                } else if elements.len() == 1
                    && let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&target_pou)
                {
                    let mut del_steps = std::collections::HashSet::new();
                    let mut del_trans = std::collections::HashSet::new();
                    for el in &elements {
                        match el {
                            crate::canvas_sfc::SfcElementKey::Step(id) => {
                                del_steps.insert(id.clone());
                            }
                            crate::canvas_sfc::SfcElementKey::Transition(id) => {
                                del_trans.insert(id.clone());
                            }
                        }
                    }

                    sfc.steps.retain(|s| !del_steps.contains(&s.id));
                    sfc.transitions.retain(|t| !del_trans.contains(&t.id));

                    for tr in &mut sfc.transitions {
                        tr.from_steps.retain(|sid| !del_steps.contains(sid));
                        tr.to_steps.retain(|sid| !del_steps.contains(sid));
                    }

                    self.sfc_selected = None;
                    self.sfc_selected_elements.clear();
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcCancelDeleteSelected => {
                self.sfc_delete_modal = None;
                Task::none()
            }
            Message::SfcConfirmDeleteSelected => {
                if let Some((pou_name, elements)) = self.sfc_delete_modal.take()
                    && let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                {
                    let mut del_steps = std::collections::HashSet::new();
                    let mut del_trans = std::collections::HashSet::new();
                    for el in &elements {
                        match el {
                            crate::canvas_sfc::SfcElementKey::Step(id) => {
                                del_steps.insert(id.clone());
                            }
                            crate::canvas_sfc::SfcElementKey::Transition(id) => {
                                del_trans.insert(id.clone());
                            }
                        }
                    }

                    sfc.steps.retain(|s| !del_steps.contains(&s.id));
                    sfc.transitions.retain(|t| !del_trans.contains(&t.id));

                    for tr in &mut sfc.transitions {
                        tr.from_steps.retain(|sid| !del_steps.contains(sid));
                        tr.to_steps.retain(|sid| !del_steps.contains(sid));
                    }

                    self.sfc_selected = None;
                    self.sfc_selected_elements.clear();
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcDisconnectStepInput(pou_name, step_id) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    for tr in &mut sfc.transitions {
                        tr.to_steps.retain(|sid| sid != &step_id);
                    }
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcDisconnectStepOutput(pou_name, step_id) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    for tr in &mut sfc.transitions {
                        tr.from_steps.retain(|sid| sid != &step_id);
                    }
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcDisconnectTransitionInput(pou_name, trans_id) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == trans_id)
                {
                    tr.from_steps.clear();
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcDisconnectTransitionOutput(pou_name, trans_id) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name)
                    && let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == trans_id)
                {
                    tr.to_steps.clear();
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcDisconnectAll(pou_name, key) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    match key {
                        crate::canvas_sfc::SfcElementKey::Step(step_id) => {
                            for tr in &mut sfc.transitions {
                                tr.from_steps.retain(|sid| sid != &step_id);
                                tr.to_steps.retain(|sid| sid != &step_id);
                            }
                        }
                        crate::canvas_sfc::SfcElementKey::Transition(trans_id) => {
                            if let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == trans_id)
                            {
                                tr.from_steps.clear();
                                tr.to_steps.clear();
                            }
                        }
                    }
                    self.track_history();
                    self.recompile_runtime();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcMoveElement(pou_name, key, (gx, gy)) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    match key {
                        crate::canvas_sfc::SfcElementKey::Step(id) => {
                            if let Some(step) = sfc.steps.iter_mut().find(|s| s.id == id) {
                                step.grid_pos = Some((gx, gy));
                                self.track_history();
                                self.modified = true;
                            }
                        }
                        crate::canvas_sfc::SfcElementKey::Transition(id) => {
                            if let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == id) {
                                tr.grid_pos = Some((gx, gy));
                                self.track_history();
                                self.modified = true;
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::SfcConnectPorts {
                pou_name,
                source,
                target,
            } => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    match (source, target) {
                        (
                            crate::canvas_sfc::SfcPortSource::StepOutput(step_id),
                            crate::canvas_sfc::SfcPortTarget::TransitionInput(trans_id),
                        )
                        | (
                            crate::canvas_sfc::SfcPortSource::TransitionInput(trans_id),
                            crate::canvas_sfc::SfcPortTarget::StepOutput(step_id),
                        )
                        | (
                            crate::canvas_sfc::SfcPortSource::StepOutput(step_id),
                            crate::canvas_sfc::SfcPortTarget::TransitionOutput(trans_id),
                        )
                        | (
                            crate::canvas_sfc::SfcPortSource::TransitionInput(trans_id),
                            crate::canvas_sfc::SfcPortTarget::StepInput(step_id),
                        ) => {
                            if let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == trans_id)
                                && !tr.from_steps.contains(&step_id)
                            {
                                tr.from_steps.push(step_id);
                                self.track_history();
                                self.modified = true;
                            }
                        }
                        (
                            crate::canvas_sfc::SfcPortSource::TransitionOutput(trans_id),
                            crate::canvas_sfc::SfcPortTarget::StepInput(step_id),
                        )
                        | (
                            crate::canvas_sfc::SfcPortSource::StepInput(step_id),
                            crate::canvas_sfc::SfcPortTarget::TransitionOutput(trans_id),
                        )
                        | (
                            crate::canvas_sfc::SfcPortSource::TransitionOutput(trans_id),
                            crate::canvas_sfc::SfcPortTarget::StepOutput(step_id),
                        )
                        | (
                            crate::canvas_sfc::SfcPortSource::StepInput(step_id),
                            crate::canvas_sfc::SfcPortTarget::TransitionInput(trans_id),
                        ) => {
                            if let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == trans_id)
                                && !tr.to_steps.contains(&step_id)
                            {
                                tr.to_steps.push(step_id);
                                self.track_history();
                                self.modified = true;
                            }
                        }
                        _ => {}
                    }
                }
                Task::none()
            }
            Message::SfcConnectSteps {
                pou_name,
                from_step,
                to_step,
            } => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let trans_id = format!("T{}", sfc_next_transition_num(sfc));
                    let pos = {
                        let p1 = sfc
                            .steps
                            .iter()
                            .find(|s| s.id == from_step)
                            .and_then(|s| s.grid_pos);
                        let p2 = sfc
                            .steps
                            .iter()
                            .find(|s| s.id == to_step)
                            .and_then(|s| s.grid_pos);
                        match (p1, p2) {
                            (Some((x1, y1)), Some((x2, y2))) => {
                                Some(((x1 + x2) / 2 + 50, (y1 + y2) / 2))
                            }
                            (Some((x, y)), None) => Some((x + 50, y + 80)),
                            _ => None,
                        }
                    };
                    sfc.transitions.push(SfcTransition {
                        id: trans_id,
                        from_steps: vec![from_step],
                        to_steps: vec![to_step],
                        receptivity: "TRUE".to_string(),
                        convergence: Default::default(),
                        divergence: Default::default(),
                        grid_pos: pos,
                    });
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcConnectTransitions {
                pou_name,
                from_trans,
                to_trans,
            } => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    let next_step = sfc_next_step_num(sfc);
                    let step_id = format!("X{next_step}");
                    let step_name = format!("Step_{next_step}");
                    let pos = {
                        let p1 = sfc
                            .transitions
                            .iter()
                            .find(|t| t.id == from_trans)
                            .and_then(|t| t.grid_pos);
                        let p2 = sfc
                            .transitions
                            .iter()
                            .find(|t| t.id == to_trans)
                            .and_then(|t| t.grid_pos);
                        match (p1, p2) {
                            (Some((x1, y1)), Some((x2, y2))) => {
                                Some((((x1 + x2) / 2 - 50).max(60), (y1 + y2) / 2))
                            }
                            (Some((x, y)), None) => Some(((x - 50).max(60), y + 80)),
                            _ => None,
                        }
                    };
                    if let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == from_trans)
                        && !tr.to_steps.contains(&step_id)
                    {
                        tr.to_steps.push(step_id.clone());
                    }
                    if let Some(tr) = sfc.transitions.iter_mut().find(|t| t.id == to_trans)
                        && !tr.from_steps.contains(&step_id)
                    {
                        tr.from_steps.push(step_id.clone());
                    }
                    sfc.steps.push(SfcStep {
                        id: step_id,
                        name: step_name,
                        kind: StepKind::Normal,
                        actions: Vec::new(),
                        grid_pos: pos,
                        ..Default::default()
                    });
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcAutoLayout(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get_mut(&pou_name) {
                    for s in &mut sfc.steps {
                        s.grid_pos = None;
                    }
                    for t in &mut sfc.transitions {
                        t.grid_pos = None;
                    }
                    sfc.assign_default_grid_positions();
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::SfcValidate(pou_name) => {
                if let Some(PouSource::Sfc(sfc)) = self.project.pous.get(&pou_name) {
                    let report = ferrite_lang_sfc::validate_sfc_topology(sfc);
                    self.status_banner = if report.is_valid {
                        format!(
                            "SFC '{pou_name}': Topology valid ({} independent parallel tree{})",
                            report.trees.len(),
                            if report.trees.len() == 1 { "" } else { "s" }
                        )
                    } else {
                        format!(
                            "SFC '{pou_name}': {} validation error(s) detected",
                            report.errors.len()
                        )
                    };
                }
                Task::none()
            }
            Message::FbdAddBlock(pou_name, kind, grid_pos) => {
                let resolved_pos =
                    grid_pos.or_else(|| Some(self.fbd_next_block_position(&pou_name)));
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name) {
                    let mut next = 1;
                    while fbd.blocks.iter().any(|b| b.id == format!("Block_{next}")) {
                        next += 1;
                    }
                    let (kind, block_id, inputs, fb_to_register) = Self::fbd_resolve_new_kind(
                        fbd,
                        &self.project.fb_instances.instances,
                        kind,
                        &format!("Block_{next}"),
                        None,
                    );

                    if fbd.blocks.iter().any(|b| b.id == block_id) {
                        return Task::none();
                    }

                    if let Some((inst_name, fb_kind)) = fb_to_register
                        && !self
                            .project
                            .fb_instances
                            .instances
                            .iter()
                            .any(|fb| fb.name == inst_name)
                    {
                        self.project
                            .fb_instances
                            .instances
                            .push(FbInstance::new(&inst_name, fb_kind));
                    }

                    fbd.blocks.push(FbdBlock {
                        id: block_id.clone(),
                        kind,
                        inputs,
                        outputs: HashMap::new(),
                        grid_pos: resolved_pos,
                    });
                    self.fbd_selected_block = Some(block_id);
                    self.track_history();
                    self.modified = self.is_dirty();
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdRemoveBlock(pou_name, block_id) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(b_idx) = fbd.blocks.iter().position(|b| b.id == block_id)
                {
                    delete_fbd_block(fbd, b_idx);
                    if self.fbd_selected_block.as_deref() == Some(block_id.as_str()) {
                        self.fbd_selected_block = None;
                    }
                    self.fbd_inline_editing = false;
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdInputSourceChanged(pou_name, block_id, pin, val_str) => {
                self.fbd_inline_editing = false;
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name) {
                    let is_numeric = val_str.trim().parse::<f64>().is_ok();
                    let is_direct_addr = val_str.trim().starts_with('%');
                    let new_src = if !is_numeric && !is_direct_addr && val_str.contains('.') {
                        let parts: Vec<&str> = val_str.split('.').collect();
                        if parts.len() == 2 && fbd.blocks.iter().any(|b| b.id == parts[0].trim()) {
                            FbdInputSource::Link {
                                from_block: parts[0].trim().to_string(),
                                from_pin: parts[1].trim().to_string(),
                            }
                        } else {
                            FbdInputSource::Value { expr: val_str }
                        }
                    } else {
                        FbdInputSource::Value { expr: val_str }
                    };

                    if let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == block_id) {
                        blk.inputs.insert(pin, new_src);
                        self.fbd_selected_block = Some(block_id);
                        self.track_history();
                        self.modified = true;
                        self.recompile_runtime();
                    }
                }
                Task::none()
            }
            Message::FbdOutputTargetChanged(pou_name, block_id, pin, target_str) => {
                self.fbd_inline_editing = false;
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == block_id)
                {
                    if target_str.trim().is_empty() {
                        blk.outputs.remove(&pin);
                    } else {
                        blk.outputs.insert(pin, target_str.trim().to_string());
                    }
                    self.fbd_selected_block = Some(block_id);
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdChangeCorrectorKind(pou_name, b_idx, new_kind) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(blk) = fbd.blocks.get_mut(b_idx)
                {
                    let instance_name = match &mut blk.kind {
                        FbdBlockKind::StandardFb { instance, fb_type } => {
                            *fb_type = Some(new_kind);
                            Some(instance.clone())
                        }
                        _ => None,
                    };

                    // Reconcile integral TI and derivative TD pins
                    if new_kind.has_integral() {
                        blk.inputs.entry("TI".to_string()).or_insert_with(|| {
                            FbdInputSource::Value {
                                expr: "5.0".to_string(),
                            }
                        });
                    } else {
                        blk.inputs.remove("TI");
                    }

                    if new_kind.has_derivative() {
                        blk.inputs.entry("TD".to_string()).or_insert_with(|| {
                            FbdInputSource::Value {
                                expr: "0.5".to_string(),
                            }
                        });
                    } else {
                        blk.inputs.remove("TD");
                    }

                    // Synchronize kind in fb_instances and runtime
                    if let Some(inst) = instance_name {
                        if let Some(fb) = self
                            .project
                            .fb_instances
                            .instances
                            .iter_mut()
                            .find(|fb| fb.name == inst)
                        {
                            fb.kind = new_kind;
                        }
                        if let Some(rt) = &mut self.runtime
                            && let Some(fb) = rt.tags.get_fb_mut(&inst)
                        {
                            fb.kind = new_kind;
                            fb.reset();
                        }
                    }

                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdBlockIdChanged(pou_name, old_id, new_id) => {
                self.fbd_inline_editing = false;
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name) {
                    let trimmed = new_id.trim().to_string();
                    if trimmed.is_empty() {
                        self.status_banner = self
                            .ui_lang
                            .tr(
                                "Block ID cannot be empty.",
                                "L'ID du bloc ne peut pas être vide.",
                            )
                            .to_string();
                        return Task::none();
                    }
                    if trimmed != old_id && fbd.blocks.iter().any(|b| b.id == trimmed) {
                        self.status_banner = format!(
                            "{} '{trimmed}'",
                            self.ui_lang.tr(
                                "Duplicate block ID rejected:",
                                "ID de bloc en double refusé :"
                            )
                        );
                        return Task::none();
                    }

                    let had_matching_instance = fbd
                        .blocks
                        .iter()
                        .find(|b| b.id == old_id)
                        .is_some_and(|blk| {
                            matches!(&blk.kind, FbdBlockKind::StandardFb { instance, .. } if instance == &old_id)
                        });

                    if trimmed != old_id && fbd.rename_block(&old_id, &trimmed).is_ok() {
                        if had_matching_instance {
                            if let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == trimmed)
                                && let FbdBlockKind::StandardFb { instance, .. } = &mut blk.kind
                            {
                                *instance = trimmed.clone();
                            }
                            if let Some(fb) = self
                                .project
                                .fb_instances
                                .instances
                                .iter_mut()
                                .find(|fb| fb.name == old_id)
                            {
                                fb.name = trimmed.clone();
                            }
                        }
                        self.fbd_selected_block = Some(trimmed);
                        self.track_history();
                        self.modified = true;
                        self.recompile_runtime();
                    }
                }
                Task::none()
            }
            Message::FbdBlockMoved(pou_name, block_id, pos) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == block_id)
                    && blk.grid_pos != Some(pos)
                {
                    blk.grid_pos = Some(pos);
                    self.track_history();
                    self.modified = true;
                }
                Task::none()
            }
            Message::FbdAddInputPin(pou_name, block_id) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == block_id)
                    && crate::fbd_geometry::is_variadic(&blk.kind)
                {
                    let mut n = blk.inputs.len() + 1;
                    while blk.inputs.contains_key(&format!("IN{n}")) {
                        n += 1;
                    }
                    let expr = match blk.kind {
                        FbdBlockKind::Add | FbdBlockKind::Mul => "0",
                        _ => "TRUE",
                    };
                    blk.inputs.insert(
                        format!("IN{n}"),
                        FbdInputSource::Value {
                            expr: expr.to_string(),
                        },
                    );
                    self.fbd_selected_block = Some(block_id);
                    self.fbd_inline_editing = true;
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdRemoveInputPin(pou_name, block_id, pin) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(b_idx) = fbd.blocks.iter().position(|b| b.id == block_id)
                    && crate::fbd_geometry::is_variadic(&fbd.blocks[b_idx].kind)
                    && fbd.blocks[b_idx].inputs.len() > 2
                    && fbd.blocks[b_idx].inputs.contains_key(&pin)
                {
                    fbd.blocks[b_idx].inputs.remove(&pin);
                    // Every inbound link pointing at the removed pin becomes a constant 0
                    // in the same mutation, keeping the program compilable.
                    for blk in &mut fbd.blocks {
                        for src in blk.inputs.values_mut() {
                            if let FbdInputSource::Link {
                                from_block,
                                from_pin,
                            } = src
                                && *from_block == block_id
                                && *from_pin == pin
                            {
                                *src = FbdInputSource::Value {
                                    expr: "0".to_string(),
                                };
                            }
                        }
                    }
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdDisconnectInput(pou_name, block_id, pin) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == block_id)
                    && blk.inputs.contains_key(&pin)
                {
                    blk.inputs.insert(
                        pin,
                        FbdInputSource::Value {
                            expr: "0".to_string(),
                        },
                    );
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdDisconnectOutput(pou_name, block_id, pin) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == block_id)
                    && blk.outputs.remove(&pin).is_some()
                {
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                }
                Task::none()
            }
            Message::FbdChangeKind(pou_name, block_id, new_kind) => {
                if let Some(PouSource::Fbd(fbd)) = self.project.pous.get_mut(&pou_name)
                    && let Some(b_idx) = fbd.blocks.iter().position(|b| b.id == block_id)
                {
                    let old_kind = fbd.blocks[b_idx].kind.clone();
                    let old_inputs = fbd.blocks[b_idx].inputs.clone();
                    let old_outputs = fbd.blocks[b_idx].outputs.clone();
                    let reset_to_defaults = matches!(
                        &new_kind,
                        FbdBlockKind::StandardFb { .. } | FbdBlockKind::Composite { .. }
                    );

                    // Switching away from a StandardFb whose instance name matches the
                    // block id unregisters that instance.
                    if let FbdBlockKind::StandardFb { instance, .. } = &old_kind
                        && instance == &block_id
                    {
                        self.project
                            .fb_instances
                            .instances
                            .retain(|fb| fb.name != *instance);
                    }

                    let (resolved_kind, inputs, fb_to_register) = if reset_to_defaults {
                        let mut next = 1;
                        while fbd.blocks.iter().any(|b| b.id == format!("Block_{next}")) {
                            next += 1;
                        }
                        let (resolved, _block_id, inputs, fb_to_register) =
                            Self::fbd_resolve_new_kind(
                                fbd,
                                &self.project.fb_instances.instances,
                                new_kind,
                                &format!("Block_{next}"),
                                Some(block_id.as_str()),
                            );
                        (resolved, inputs, fb_to_register)
                    } else {
                        (
                            new_kind.clone(),
                            Self::remap_inputs_for_kind(&new_kind, &old_inputs),
                            None,
                        )
                    };

                    // A StandardFb block id must equal its instance name; renaming through
                    // `rename_block` rewires all downstream link references.
                    if let FbdBlockKind::StandardFb { instance, .. } = &resolved_kind
                        && instance != &block_id
                        && (fbd.blocks.iter().any(|b| b.id == *instance)
                            || fbd.rename_block(&block_id, instance).is_err())
                    {
                        return Task::none();
                    }

                    if let Some((inst_name, fb_kind)) = fb_to_register
                        && !self
                            .project
                            .fb_instances
                            .instances
                            .iter()
                            .any(|fb| fb.name == inst_name)
                    {
                        self.project
                            .fb_instances
                            .instances
                            .push(FbInstance::new(&inst_name, fb_kind));
                    }

                    let new_id = match &resolved_kind {
                        FbdBlockKind::StandardFb { instance, .. } => instance.clone(),
                        _ => block_id.clone(),
                    };

                    let dropped_inputs: std::collections::HashSet<String> = old_inputs
                        .keys()
                        .filter(|pin| !inputs.contains_key(*pin))
                        .cloned()
                        .collect();
                    let dropped_count = dropped_inputs.len()
                        + if reset_to_defaults {
                            old_outputs.len()
                        } else {
                            0
                        };

                    if !dropped_inputs.is_empty() {
                        for blk in &mut fbd.blocks {
                            for src in blk.inputs.values_mut() {
                                if let FbdInputSource::Link {
                                    from_block,
                                    from_pin,
                                } = src
                                    && (*from_block == block_id || *from_block == new_id)
                                    && dropped_inputs.contains(from_pin)
                                {
                                    *src = FbdInputSource::Value {
                                        expr: "0".to_string(),
                                    };
                                }
                            }
                        }
                    }

                    if let Some(blk) = fbd.blocks.iter_mut().find(|b| b.id == new_id) {
                        blk.kind = resolved_kind;
                        blk.inputs = inputs;
                        if reset_to_defaults {
                            blk.outputs = HashMap::new();
                        }
                    }
                    self.fbd_selected_block = Some(new_id);
                    self.track_history();
                    self.modified = true;
                    self.recompile_runtime();
                    if dropped_count > 0 && !self.status_banner.starts_with("Compilation error") {
                        self.status_banner = format!("{dropped_count} pins reset");
                    }
                }
                Task::none()
            }
            Message::FbdInlineEditingChanged(active) => {
                self.fbd_inline_editing = active;
                Task::none()
            }
            Message::FbdViewportChanged(pou_name, pan, zoom, size) => {
                self.fbd_viewport.insert(pou_name, (pan, zoom, size));
                Task::none()
            }
            Message::None | Message::WindowCreated(_) => Task::none(),
            _ => Task::none(),
        }
    }
}
