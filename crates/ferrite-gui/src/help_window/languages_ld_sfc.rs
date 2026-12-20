//! Categories 2 & 3: Ladder Diagram (LD) and Grafcet / SFC help topics.

use iced::Element;
use iced::widget::column;

use super::widgets::{
    Availability, callout_box, code_snippet, paragraph, section_title, symbol_card, table_card,
    topic_header,
};
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

// ---------------------------------------------------------------------------
// 2. Ladder Diagram (LD)
// ---------------------------------------------------------------------------

pub(super) fn render_ld_contacts<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Ladder Diagram (LD) Contacts Reference",
                "Référence des Contacts Ladder (LD)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Contacts test the boolean state of direct addresses (%IX/%QX/%MX) or named BOOL tags. When satisfied, power flow passes from left to right along the rung.",
            "Les contacts testent l'état booléen d'adresses directes (%IX/%QX/%MX) ou de variables BOOL. Lorsque la condition est vraie, le flux d'énergie passe de gauche à droite."
        )),
        section_title(lang.tr("All 4 Contact Types", "Les 4 Types de Contacts")),
        symbol_card(
            "--[ ]--",
            lang.tr("Normally Open (NO) Contact", "Contact Normalement Ouvert (NO)"),
            lang.tr("Examine If Closed (XIC)", "Vérifier Si Fermé (XIC)"),
            lang.tr(
                "Passes power flow when incoming power is TRUE and the bound tag evaluates to TRUE (1).",
                "Transmet le flux lorsque l'alimentation amont et la variable associée valent VRAI (1).",
            ),
            lang.tr(
                "--[ Start_Button ]--  (Conducts when Start_Button is TRUE)",
                "--[ Start_Button ]--  (Conduit lorsque Start_Button vaut VRAI)",
            ),
        ),
        symbol_card(
            "--[/]--",
            lang.tr("Normally Closed (NC) Contact", "Contact Normalement Fermé (NC)"),
            lang.tr("Examine If Open (XIO)", "Vérifier Si Ouvert (XIO)"),
            lang.tr(
                "Passes power flow when incoming power is TRUE and the bound tag evaluates to FALSE (0).",
                "Transmet le flux lorsque l'alimentation amont est VRAIE et la variable vaut FAUX (0).",
            ),
            lang.tr(
                "--[/ E_Stop_Pushed ]--  (Conducts while E_Stop_Pushed is FALSE)",
                "--[/ E_Stop_Pushed ]--  (Conduit tant que E_Stop_Pushed vaut FAUX)",
            ),
        ),
        symbol_card(
            "--[P]--",
            lang.tr("Rising Edge Pulse Contact", "Contact Front Montant (Impulsion P)"),
            lang.tr("Positive Transition Detector", "Détecteur de Transition Positive"),
            lang.tr(
                "Passes power flow for exactly ONE scan cycle when the bound signal transitions 0 -> 1 (and incoming power is TRUE). Edge history is tracked every scan regardless of upstream power.",
                "Transmet le flux pendant exactement UN cycle lors du front montant 0 -> 1 de la variable (avec flux amont actif). L'état précédent du signal est suivi à chaque cycle.",
            ),
            lang.tr(
                "--[P Cycle_Trigger ]--  (1-scan pulse on 0 -> 1 transition)",
                "--[P Cycle_Trigger ]--  (Impulsion d'un cycle sur front 0 -> 1)",
            ),
        ),
        symbol_card(
            "--[N]--",
            lang.tr("Falling Edge Pulse Contact", "Contact Front Descendant (Impulsion N)"),
            lang.tr("Negative Transition Detector", "Détecteur de Transition Négative"),
            lang.tr(
                "Passes power flow for exactly ONE scan cycle when the bound signal transitions 1 -> 0 (and incoming power is TRUE).",
                "Transmet le flux pendant exactement UN cycle lors du front descendant 1 -> 0 de la variable (avec flux amont actif).",
            ),
            lang.tr(
                "--[N Sensor_Clear ]--  (1-scan pulse on 1 -> 0 transition)",
                "--[N Sensor_Clear ]--  (Impulsion d'un cycle sur front 1 -> 0)",
            ),
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_ld_coils<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Ladder Diagram (LD) Coils Reference",
                "Référence des Bobines Ladder (LD)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Coils sit on the right rail of a rung (multiple parallel coils are supported per rung) and write boolean values to writable tags or %Q/%M addresses. SFC introspection symbols (X<i>.state) cannot be written by Ladder coils.",
            "Les bobines terminent le rung côté rail droit (plusieurs bobines en parallèle sont supportées) et écrivent dans des variables BOOL ou adresses %Q/%M. Les symboles X<i>.state sont protégés en écriture."
        )),
        section_title(lang.tr("All 6 Coil Types", "Les 6 Types de Bobines")),
        symbol_card(
            "--( )--",
            lang.tr("Normal Output Coil", "Bobine de Sortie Normale"),
            lang.tr("Continuous Assignment", "Affectation Continue"),
            lang.tr(
                "Writes TRUE when rung power reaches the coil, and FALSE when rung power is lost.",
                "Écrit VRAI tant que le flux atteint la bobine, et FAUX dès que le flux disparaît.",
            ),
            "Run_Permissive ---> --( Motor_Contactor )--",
        ),
        symbol_card(
            "--(/)--",
            lang.tr("Negated / Inverted Coil", "Bobine Inversée"),
            lang.tr("Inverted Assignment", "Affectation Inversée"),
            lang.tr(
                "Writes the logical negation of incoming rung power: TRUE when unpowered, FALSE when powered.",
                "Écrit la négation logique du flux entrant : VRAI sans flux, FAUX avec flux.",
            ),
            "Fault_Active ---> --(/) Ready_Lamp --",
        ),
        symbol_card(
            "--[S]--",
            lang.tr("Set (Latch) Coil", "Bobine d'Enclenchement (Set / Latch)"),
            lang.tr("Retentive Latch", "Verrouillage"),
            lang.tr(
                "Sets target to TRUE when rung power is TRUE. Leaves target untouched when rung power drops.",
                "Force la cible à VRAI quand le flux arrive. Ne la modifie pas lorsque le flux retombe.",
            ),
            "Start_Pulse ---> --[S] Run_Latched --",
        ),
        symbol_card(
            "--[R]--",
            lang.tr("Reset (Unlatch) Coil", "Bobine de Déclenchement (Reset / Unlatch)"),
            lang.tr("Retentive Unlatch", "Déverrouillage"),
            lang.tr(
                "Forces target to FALSE when rung power is TRUE. Clears a previously latched Set coil.",
                "Force la cible à FAUX quand le flux arrive. Annule l'effet d'une bobine Set.",
            ),
            "Stop_Signal ---> --[R] Run_Latched --",
        ),
        symbol_card(
            "--(P)--",
            lang.tr("Rising Edge Output Coil", "Bobine Front Montant (P)"),
            lang.tr("Positive Power-Flow Pulse", "Impulsion sur Front Montant du Flux"),
            lang.tr(
                "Writes TRUE for ONE scan cycle when incoming rung power transitions from FALSE to TRUE, and FALSE on all other scans.",
                "Écrit VRAI pendant UN cycle lorsque le flux du rung passe de FAUX à VRAI, puis FAUX ensuite.",
            ),
            "Part_Present ---> --(P) Count_Pulse --",
        ),
        symbol_card(
            "--(N)--",
            lang.tr("Falling Edge Output Coil", "Bobine Front Descendant (N)"),
            lang.tr("Negative Power-Flow Pulse", "Impulsion sur Front Descendant du Flux"),
            lang.tr(
                "Writes TRUE for ONE scan cycle when incoming rung power transitions from TRUE to FALSE, and FALSE on all other scans.",
                "Écrit VRAI pendant UN cycle lorsque le flux du rung passe de VRAI à FAUX, puis FAUX ensuite.",
            ),
            "Cycle_Active ---> --(N) End_Of_Cycle_Pulse --",
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_ld_branches<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Rung Branches, Power Flow & Loop Rules",
                "Branches de Rung, Flux d'Énergie & Boucles"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Ladder rungs support series chains, nested parallel OR branches, and multiple parallel right-rail coils. In the Studio canvas, drop a contact onto an existing contact to create a parallel branch, or drag contacts/coils to reorder.",
            "Les rungs Ladder supportent les chaînes en série, les branches parallèles OU imbriquées et plusieurs bobines en parallèle. Dans le Studio, déposez un contact sur un autre pour créer une branche parallèle."
        )),
        section_title(lang.tr("Series vs Parallel Power Flow", "Flux Série vs Parallèle")),
        code_snippet(lang.tr(
            concat!(
                "+-- Left Power Rail                                      Right Rail --+\n",
                "|                                                                     |\n",
                "|   +--[ Start_PB ]--+---[ Safety_OK ]---------------+---( Motor )----+  (OR Branch / Seal-In)\n",
                "|   |                |                               |\n",
                "|   +--[ Motor_Aux ]-+                               +---( Lamp_Run )-+  (Parallel Coil)\n",
                "|                                                                     |\n",
                "+---------------------------------------------------------------------+"
            ),
            concat!(
                "+-- Rail Gauche                                          Rail Droit --+\n",
                "|                                                                     |\n",
                "|   +--[ Start_PB ]--+---[ Safety_OK ]---------------+---( Motor )----+  (Branche OU / Auto-Maintien)\n",
                "|   |                |                               |\n",
                "|   +--[ Motor_Aux ]-+                               +---( Lamp_Run )-+  (Bobine Parallèle)\n",
                "|                                                                     |\n",
                "+---------------------------------------------------------------------+"
            ),
        )),
        callout_box(
            lang.tr(
                "Non-Short-Circuiting Evaluation & Branch Dissolution",
                "Évaluation Complète & Dissolution Automatique"
            ),
            lang.tr(
                "The LD runtime evaluates every parallel branch leg each scan (no short-circuiting) so edge contacts, Math/Move, and Inline FB blocks update deterministically. In the Studio LD editor, deleting the last element of a parallel leg automatically dissolves empty paths and unwraps single-leg branches.",
                "Le moteur LD évalue toutes les branches parallèles à chaque cycle pour garantir la mise à jour des fronts, calculs et FB intégrés. Dans l'éditeur Studio, supprimer le dernier élément d'une branche dissout automatiquement les chemins vides."
            ),
            StudioTheme::ACCENT_INDIGO,
        ),
        callout_box(
            lang.tr("Inter-Rung Loop Detection", "Détection de Boucles Inter-Rungs"),
            lang.tr(
                "Same-rung seal-in feedback (e.g. Motor_Aux in the same rung that drives Motor_Aux) is valid. However, mutual write->read cycles across distinct rungs (Rung 1 writes A and reads B while Rung 2 writes B and reads A) are rejected at validation as a CombinationalLoop.",
                "L'auto-maintien au sein d'un même rung est valide. En revanche, un cycle lecture/écriture mutuel entre rungs distincts est rejeté à la validation (CombinationalLoop)."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_ld_compare_math<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Comparison & Math/Move Rung Blocks",
                "Blocs de Comparaison & Calcul Math/Move sur Rung"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Inline Compare and Math/Move blocks sit directly on a rung. Select any element on the Studio LD canvas to edit its operator, operands, and destination in the Bottom Inspector Context Bar.",
            "Les blocs Compare et Math/Move s'insèrent directement dans un rung. Sélectionnez un élément sur le canvas LD pour modifier ses opérandes et sa destination dans la barre d'inspecteur en bas."
        )),
        section_title(lang.tr("Comparison Blocks (LdCompareOp)", "Blocs de Comparaison (LdCompareOp)")),
        paragraph(lang.tr(
            "A Compare block passes power flow only when incoming power is TRUE and the relational test between Left and Right operands evaluates to TRUE. Operands may be literals or readable tags (excluding incompatible Bool/non-Bool pairs).",
            "Un bloc Compare transmet le flux uniquement si le flux entrant est VRAI et que le test relationnel entre Gauche et Droite est VRAI."
        )),
        table_card(
            &[
                lang.tr("Operator", "Opérateur"),
                lang.tr("Symbol", "Symbole"),
                lang.tr("Condition For Power Flow", "Condition de Continuité"),
            ],
            &[
                &["EQ", "==", lang.tr("Left equals Right", "Gauche égal à Droite")],
                &["NE", "<>", lang.tr("Left not equal to Right", "Gauche différent de Droite")],
                &["GT", ">", lang.tr("Left strictly greater than Right", "Gauche strictement supérieur à Droite")],
                &["GE", ">=", lang.tr("Left greater than or equal to Right", "Gauche supérieur ou égal à Droite")],
                &["LT", "<", lang.tr("Left strictly less than Right", "Gauche strictement inférieur à Droite")],
                &["LE", "<=", lang.tr("Left less than or equal to Right", "Gauche inférieur ou égal à Droite")],
            ],
        ),
        code_snippet(lang.tr(
            concat!(
                "+-- Left Rail                                                      Right Rail --+\n",
                "|                                                                                |\n",
                "|   +--[ Start_PB ]--+---[ CMP: Tank_Level > 75.0 ]---------------+---( Fill_Stop )--+\n",
                "|                                                                                |\n",
                "+--------------------------------------------------------------------------------+"
            ),
            concat!(
                "+-- Rail Gauche                                                    Rail Droit --+\n",
                "|                                                                                |\n",
                "|   +--[ Start_PB ]--+---[ CMP: Tank_Level > 75.0 ]---------------+---( Fill_Stop )--+\n",
                "|                                                                                |\n",
                "+--------------------------------------------------------------------------------+"
            ),
        )),
        section_title(lang.tr("Math & Move Operations (LdMathOp)", "Opérations Math & Move (LdMathOp)")),
        paragraph(lang.tr(
            "Math/Move blocks execute only when energized by incoming power flow (returning FALSE without modifying dest when unpowered, and TRUE after writing dest when energized).",
            "Les blocs Math/Move ne s'exécutent que lorsque le flux amont est actif (renvoient FAUX sans écrire dest s'ils ne sont pas alimentés)."
        )),
        symbol_card(
            "[MOVE]",
            lang.tr("Data Move / Transfer", "Transfert de Données (MOVE)"),
            "input1 -> dest",
            lang.tr(
                "Copies literal or variable input1 into destination tag dest (coercing to dest type) when energized.",
                "Copie le littéral ou la variable input1 vers dest (avec conversion vers le type cible) lorsque alimenté.",
            ),
            "MOVE: 100 -> Target_Speed",
        ),
        symbol_card(
            "[ADD / SUB]",
            lang.tr("Addition & Subtraction", "Addition & Soustraction"),
            "input1 (+/-) input2 -> dest",
            lang.tr(
                "Computes input1 + input2 or input1 - input2 into dest. If input2 is omitted, defaults to 0.",
                "Calcule input1 + input2 ou input1 - input2 vers dest (input2 vaut 0 par défaut s'il est omis).",
            ),
            "ADD: Part_Count + 1 -> Part_Count",
        ),
        symbol_card(
            "[MUL / DIV]",
            lang.tr("Multiplication & Division", "Multiplication & Division"),
            "input1 (* or /) input2 -> dest",
            lang.tr(
                "Multiplies or divides input1 by input2 into dest. DIV requires input2 and rejects zero divisors (both literal 0/0.0 at validation and runtime DivisionByZero).",
                "Multiplie ou divise input1 par input2 vers dest. DIV exige input2 et protège contre la division par zéro.",
            ),
            "DIV: Raw_Analog / 10.0 -> Scaled_Pressure",
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_ld_inline_fb<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Inline Function Blocks in Ladder Rungs",
                "Blocs Fonctionnels Intégrés en Rung Ladder"
            ),
            &[Availability::RustLibrary, Availability::StudioGui],
            lang,
        ),
        paragraph(lang.tr(
            "Ladder rungs can invoke any registered Standard Function Block instance (`LdElement::InlineFb`) directly inline on the power rail.",
            "Les rungs Ladder peuvent appeler toute instance de Bloc Fonctionnel Standard enregistrée (`LdElement::InlineFb`) directement sur le rail d'énergie."
        )),
        section_title(lang.tr("Execution & Pin Binding Contract", "Contrat d'Exécution & Brochage")),
        code_snippet(lang.tr(
            concat!(
                "+-- Left Rail                                                          Right Rail --+\n",
                "|                                                                                     |\n",
                "|   +--[ Sensor_Trip ]---+----[ TON: Timer_1 ]----+--------------( Valve_Open )---+   |\n",
                "|                        |  enable_pin: IN        |                                   |\n",
                "|                        |  PT := T#3s            |                                   |\n",
                "|                        |  ET => Elapsed         |                                   |\n",
                "|                        |  power_out = fb.q      |                                   |\n",
                "|                        +------------------------+                                   |\n",
                "+-------------------------------------------------------------------------------------+"
            ),
            concat!(
                "+-- Rail Gauche                                                        Rail Droit --+\n",
                "|                                                                                     |\n",
                "|   +--[ Sensor_Trip ]---+----[ TON: Timer_1 ]----+--------------( Valve_Open )---+   |\n",
                "|                        |  enable_pin: IN        |                                   |\n",
                "|                        |  PT := T#3s            |                                   |\n",
                "|                        |  ET => Elapsed         |                                   |\n",
                "|                        |  power_out = fb.q      |                                   |\n",
                "|                        +------------------------+                                   |\n",
                "+-------------------------------------------------------------------------------------+"
            ),
        )),
        table_card(
            &[
                lang.tr("Field", "Champ"),
                lang.tr("Default / Rule", "Défaut / Règle"),
                lang.tr("Behavior", "Comportement"),
            ],
            &[
                &[
                    "enable_pin",
                    "\"IN\" (BOOL)",
                    lang.tr(
                        "Incoming rung power is written directly to enable_pin (e.g. \"IN\" on TON/TOF/TP, \"CU\" on CTU, \"EN\" on PID). Note: \"EN\" is only valid on PID/correctors, not TON.",
                        "Le flux entrant est écrit directement sur enable_pin (\"IN\" par défaut, \"CU\" sur CTU, \"EN\" sur PID). \"EN\" n'existe pas sur TON.",
                    ),
                ],
                &[
                    "inputs",
                    "Vec<(pin, expr)>",
                    lang.tr(
                        "Assigns literals (e.g. T#3s, 16#FF, BOOL#TRUE) or readable tags to FB input pins, statically type-checked at compile time.",
                        "Affecte des littéraux (T#3s, 16#FF, BOOL#TRUE) ou variables aux broches d'entrée avec vérification de type.",
                    ),
                ],
                &[
                    "outputs",
                    "Vec<(pin, tag)>",
                    lang.tr(
                        "Writes FB output pins (e.g. Q, ET, CV, OUT) to writable tags/%Q/%M (cannot target SFC read-only symbols).",
                        "Écrit les broches de sortie (Q, ET, CV, OUT) vers des variables/%Q/%M modifiables.",
                    ),
                ],
                &[
                    lang.tr("Power Out", "Sortie Flux"),
                    "fb.q (BOOL)",
                    lang.tr(
                        "Rung power continuation after an InlineFb always equals the block's Q output (not a separate ENO pin).",
                        "La continuité du flux en sortie d'un InlineFb correspond toujours à la sortie Q du bloc (pas de broche ENO séparée).",
                    ),
                ],
            ],
        ),
        callout_box(
            lang.tr("Studio Editor Support Status", "Statut dans l'Éditeur Studio"),
            lang.tr(
                "Existing InlineFb blocks in .ld.json files render as `[FB: instance]`, highlight power flow, and can be selected, dragged, or deleted in the LD canvas. Adding new InlineFb blocks or editing their pin maps is currently done via `.ld.json` and `symbols/fb_instances.toml`.",
                "Les blocs InlineFb présents dans `.ld.json` s'affichent (`[FB: instance]`), peuvent être sélectionnés, déplacés ou supprimés sur le canvas LD. L'ajout de nouveaux InlineFb et l'édition de leurs broches s'effectuent dans `.ld.json` et `symbols/fb_instances.toml`."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

// ---------------------------------------------------------------------------
// 3. Grafcet / SFC
// ---------------------------------------------------------------------------

pub(super) fn render_sfc_steps<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Grafcet / SFC Steps & Macro Drill-Down",
                "Étapes Grafcet / SFC & Sous-Grafcets Macro"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Sequential Function Chart (SFC / IEC 60848 Grafcet) models sequential processes using Steps, Transitions (receptivities), and Step Actions. Click a step's kind badge on the Studio canvas to cycle Initial / Normal / Macro, or click its name pill to rename inline.",
            "Le Grafcet (CEI 60848 / SFC) modélise les automatismes séquentiels par Étapes, Transitions (réceptivités) et Actions. Cliquez sur le badge d'une étape sur le canvas pour basculer Initiale / Normale / Macro, ou sur son nom pour le modifier."
        )),
        section_title(lang.tr("All 3 Step Classifications", "Les 3 Classifications d'Étapes")),
        symbol_card(
            "[[ 0 ]]",
            lang.tr("Initial Step", "Étape Initiale"),
            lang.tr("Double Frame / Active at Startup", "Double Encadrement / Active au Démarrage"),
            lang.tr(
                "Automatically activated on scan 1 (and after Warm/Cold Restart). Every connected SFC graph component with transitions must contain at least one Initial step.",
                "Activée automatiquement au cycle 1 (et après redémarrage Chaud/Froid). Chaque composante connexe comportant des transitions doit avoir au moins une étape initiale.",
            ),
            lang.tr(
                "Step 0: Initial safe wait state",
                "Étape 0 : État initial d'attente sécurisé",
            ),
        ),
        symbol_card(
            "[ 1 ]",
            lang.tr("Normal Step", "Étape Normale"),
            lang.tr("Single Frame / Sequential State", "Simple Encadrement / État Séquentiel"),
            lang.tr(
                "Activated when an immediate upstream transition clears, and deactivated when its downstream transition clears.",
                "Activée lorsqu'une transition amont est franchie, et désactivée au franchissement d'une transition aval.",
            ),
            "Step 1: Fill_Tank, Step 2: Heat_Fluid",
        ),
        symbol_card(
            "[[M1]]",
            lang.tr("Macro Step", "Étape Macro"),
            lang.tr("Encapsulated Sub-Grafcet (macro_sfc)", "Sous-Grafcet Encapsulé (macro_sfc)"),
            lang.tr(
                "Encapsulates a nested SfcProgram (`macro_sfc`) expanded at compile time. Requires an entry step (`SM_IN` or Initial step) and exit step (`SM_OUT`, or falls back to the last step). Macro steps without `macro_sfc` are rejected at compile time.",
                "Encapsule un sous-grafcet (`macro_sfc`) développé à la compilation. Requiert une étape d'entrée (`SM_IN` ou Initiale) et de sortie (`SM_OUT`).",
            ),
            lang.tr(
                "Studio Inspector: click 'Open Macro SFC [->]' and use '<- Back to Main SFC' breadcrumb",
                "Inspecteur Studio : cliquez 'Open Macro SFC [->]' puis le fil d'Ariane '<- Back to Main SFC'",
            ),
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sfc_actions<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "SFC Action Qualifiers (N, S, R, L, D, P, F, FZ)",
                "Qualificateurs d'Action SFC (N, S, R, L, D, P, F, FZ)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Click `[+ Act]` on a step in the Studio SFC canvas to add an action, click the qualifier badge to choose from all 8 qualifiers, and click the target or duration pill to edit inline.",
            "Cliquez sur `[+ Act]` sur une étape du canvas SFC pour ajouter une action, sur le badge qualificateur pour choisir parmi les 8 modes, et sur la cible ou durée pour éditer sur place."
        )),
        section_title(lang.tr("All 8 Action Qualifiers", "Les 8 Qualificateurs d'Action")),
        table_card(
            &[
                lang.tr("Qualifier", "Qualif."),
                lang.tr("Name", "Nom"),
                lang.tr("Runtime Behavior", "Comportement à l'Exécution"),
            ],
            &[
                &[
                    "N",
                    lang.tr("Non-Stored", "Non-Mémorisé"),
                    lang.tr(
                        "Bool target is TRUE while the step is active and reset to FALSE on step deactivation.",
                        "La variable booléenne vaut VRAI tant que l'étape est active et retombe à FAUX à la désactivation.",
                    ),
                ],
                &[
                    "S",
                    lang.tr("Set / Stored", "Mémorisé (Set)"),
                    lang.tr(
                        "On step rising edge, sets bool target TRUE (or runs ST statements once). Persists after step deactivation.",
                        "Sur front montant d'étape, met le booléen à VRAI (ou exécute le ST une fois). Persiste après désactivation.",
                    ),
                ],
                &[
                    "R",
                    lang.tr("Reset", "Remise à Zéro"),
                    lang.tr(
                        "On step rising edge, sets bool target FALSE (or runs ST statements once), clearing prior Set actions.",
                        "Sur front montant d'étape, met le booléen à FAUX (ou exécute le ST une fois).",
                    ),
                ],
                &[
                    "L",
                    lang.tr("Time Limited", "Limité dans le Temps"),
                    lang.tr(
                        "Requires duration (e.g. T#5s). Bool target is TRUE while step is active AND elapsed_ms < duration_ms.",
                        "Exige une durée (ex. T#5s). VRAI tant que l'étape est active ET elapsed_ms < duration_ms.",
                    ),
                ],
                &[
                    "D",
                    lang.tr("Time Delayed", "Retardé"),
                    lang.tr(
                        "Requires duration (e.g. T#3s). Bool target becomes TRUE once elapsed_ms >= duration_ms while active; resets on deactivation.",
                        "Exige une durée (ex. T#3s). Passe à VRAI quand elapsed_ms >= duration_ms ; retombe à la désactivation.",
                    ),
                ],
                &[
                    "P",
                    lang.tr("Pulse", "Impulsion"),
                    lang.tr(
                        "Fires for ONE scan on step rising edge (sets bool TRUE for 1 scan or runs inline ST statements once).",
                        "S'exécute pendant UN cycle sur front montant d'étape (booléen à VRAI 1 cycle ou ST exécuté une fois).",
                    ),
                ],
                &[
                    "F",
                    lang.tr("Force ON", "Forçage à 1 (F)"),
                    lang.tr(
                        "While step is active, forces target boolean symbol (or another chart's <pou>.X<i>.state) to TRUE; unforces on deactivation.",
                        "Tant que l'étape est active, force le booléen cible (ou <pou>.X<i>.state) à VRAI ; déforce à la désactivation.",
                    ),
                ],
                &[
                    "FZ",
                    lang.tr("Force OFF", "Forçage à 0 (FZ)"),
                    lang.tr(
                        "While step is active, forces target boolean symbol (or <pou>.X<i>.state) to FALSE; unforces on deactivation.",
                        "Tant que l'étape est active, force le booléen cible (ou <pou>.X<i>.state) à FAUX ; déforce à la désactivation.",
                    ),
                ],
            ],
        ),
        callout_box(
            lang.tr(
                "Action Target Rule: Boolean Tags vs. Inline ST",
                "Règle des Cibles d'Action : Booléens vs ST en Ligne"
            ),
            lang.tr(
                "A boolean target (e.g. `Valve_1`, `%QX0.0`, or `OtherSfc.X1.state`) works with ALL 8 qualifiers. Inline Structured Text statements (`:=` or function/FB calls like `Count := Count + 1;`) are permitted ONLY with `P`, `S`, and `R` — the SFC compiler rejects inline ST on `N`, `L`, `D`, `F`, and `FZ`.",
                "Une cible booléenne (`Valve_1`, `%QX0.0`, `OtherSfc.X1.state`) fonctionne avec les 8 qualificateurs. Les instructions ST en ligne (`:=` ou appels avec `(...)`) ne sont autorisées qu'avec `P`, `S` et `R` — elles sont rejetées à la compilation pour `N`, `L`, `D`, `F` et `FZ`."
            ),
            StudioTheme::ACCENT_EMERALD,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sfc_div_conv<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Divergences, Convergences, IEC 60848 & Topology Validation",
                "Divergences, Convergences, Règles CEI 60848 & Validation Topologique"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "SFC topologies express simultaneous parallel branches (AND) and mutually exclusive alternative branches (OR). Drag from any step or transition port to wire; dragging Step->Step auto-inserts a Transition, and Transition->Transition auto-inserts a Step.",
            "Les topologies SFC expriment les branches parallèles simultanées (ET) et les aiguillages exclusifs (OU). Glissez d'un port à un autre pour câbler ; Étape->Étape insère automatiquement une Transition et inversement."
        )),
        section_title(lang.tr("Parallel vs Alternative Structures", "Structures Parallèles vs Alternatives")),
        symbol_card(
            "===",
            lang.tr(
                "AND Divergence / Convergence (Double Bar)",
                "Divergence / Convergence ET (Double Barre)",
            ),
            lang.tr("Simultaneous Sequences", "Séquences Simultanées"),
            lang.tr(
                "AND Divergence: 1 transition activates multiple downstream steps simultaneously.\n\
                 AND Convergence: 1 transition waits until ALL upstream steps are active AND its receptivity is TRUE.",
                "Divergence ET : 1 transition active simultanément plusieurs étapes aval.\n\
                 Convergence ET : 1 transition ne franchit que si TOUTES les étapes amont sont actives ET la réceptivité est VRAIE.",
            ),
            "Step 1 ---> [ t1 ] ===> Step 2 || Step 3",
        ),
        symbol_card(
            "---",
            lang.tr(
                "OR Divergence / Convergence (Single Bar)",
                "Divergence / Convergence OU (Simple Barre)",
            ),
            lang.tr("Alternative Selection (Priority Order)", "Aiguillage Exclusif (Ordre de Priorité)"),
            lang.tr(
                "OR Divergence: 1 upstream step fans out to multiple separate transitions (priority follows transition order; claiming a step prevents lower-priority branches from firing in the same scan).\n\
                 OR Convergence: multiple separate transitions feed into a common downstream step.",
                "Divergence OU : 1 étape mène à plusieurs transitions distinctes (priorité selon l'ordre des transitions).\n\
                 Convergence OU : plusieurs transitions distinctes convergent vers une même étape aval.",
            ),
            "Step 10 -> [ Auto_Mode ] -> Step 11   OR   Step 10 -> [ Manual_Mode ] -> Step 12",
        ),
        section_title(lang.tr("IEC 60848 Evolution Rules & Validation", "Règles d'Évolution CEI 60848 & Validation")),
        table_card(
            &[
                lang.tr("Rule", "Règle"),
                lang.tr("Principle", "Principe"),
                lang.tr("Runtime & Validator Behavior", "Comportement Moteur & Validateur"),
            ],
            &[
                &[
                    "1",
                    lang.tr("Initial Situation", "Situation Initiale"),
                    lang.tr(
                        "Scan 1 activates Initial steps unconditionally and runs their actions before transition evaluation begins on subsequent scans.",
                        "Le cycle 1 active les étapes initiales sans franchissement de transition ; les transitions s'évaluent dès le cycle suivant.",
                    ),
                ],
                &[
                    "2",
                    lang.tr("Clearance Condition", "Condition de Franchissement"),
                    lang.tr(
                        "A transition clears iff all upstream steps are active AND its receptivity ST expression evaluates to TRUE.",
                        "Une transition est franchie ssi toutes ses étapes amont sont actives ET sa réceptivité vaut VRAI.",
                    ),
                ],
                &[
                    "3-4",
                    lang.tr("Simultaneous Evolution", "Évolution Simultanée"),
                    lang.tr(
                        "All clearable transitions in the scan clear together (one wave per scan), deactivating from_steps and activating to_steps.",
                        "Toutes les transitions franchissables évoluent ensemble (une vague par cycle), désactivant l'amont et activant l'aval.",
                    ),
                ],
                &[
                    "5",
                    lang.tr("Conflict Priority", "Activation & Désactivation Simultanées"),
                    lang.tr(
                        "If a step is simultaneously cleared and activated in the same wave, activation wins and the step remains ACTIVE.",
                        "Si une étape est simultanément désactivée et activée dans la même vague, elle reste ACTIVE.",
                    ),
                ],
            ],
        ),
        callout_box(
            lang.tr("Live Topology Validator & Auto-Sort", "Validateur Topologique & Auto-Sort"),
            lang.tr(
                "Click `Check Topology` (or inspect the live red error badge) to detect duplicate/ambiguous step IDs, dangling step refs, invalid AND/OR splits or alternation, missing Initial steps in connected subgraphs, orphan transitions, and missing L/D durations. `Auto-Sort Layout` reorganizes the chart cleanly.",
                "Cliquez sur `Check Topology` (ou le badge d'erreur rouge) pour détecter doublons d'ID, références manquantes, divergences/convergences invalides, absence d'étape initiale, transitions orphelines ou durées L/D manquantes. `Auto-Sort Layout` réorganise le graphe."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sfc_introspection<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Grafcet Introspection Symbols (X<i>.state, X<i>.t)",
                "Symboles d'Introspection Grafcet (X<i>.state, X<i>.t)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Every SFC step registers introspection symbols in the global TagTable. Own-POU bare references (like X2.state or Fill.t) are automatically scoped to `<pou>.X<i>.*` at compile time so multiple SFC charts never collide.",
            "Chaque étape SFC publie automatiquement des symboles d'introspection dans la TagTable globale. Les références locales (X2.state ou Fill.t) sont préfixées par `<pou>.` à la compilation pour éviter toute collision entre grafcets."
        )),
        section_title(lang.tr("Auto-Exposed Step Variables", "Variables d'Étape Auto-Exposées")),
        symbol_card(
            "X<i>.state",
            lang.tr("Step Activity Status (BOOL)", "État d'Activité de l'Étape (BOOL)"),
            lang.tr("Read-Only Outside SFC", "Lecture Seule hors SFC"),
            lang.tr(
                "TRUE while step <i> is active, FALSE otherwise. Also accessible as `<pou>.X<i>.state`, `<step_name>.state`, or `<pou>.<step_name>.state`.",
                "VRAI tant que l'étape <i> est active, FAUX sinon. Également accessible via `<pou>.X<i>.state`, `<nom_étape>.state` ou `<pou>.<nom_étape>.state`.",
            ),
            "LD: --[ batch_seq.X2.state ]--   |   ST: IF X2.state THEN ... END_IF;",
        ),
        symbol_card(
            "X<i>.t",
            lang.tr("Step Elapsed Active Duration (TIME)", "Temps Écoulé dans l'Étape (TIME)"),
            lang.tr("Step Activity Timer (ms)", "Chronomètre d'Activité (ms)"),
            lang.tr(
                "Accumulates virtual time (ms) since step <i> was activated and resets to T#0ms on deactivation or transition firing. Updated BEFORE receptivities are evaluated each scan.",
                "Accumule le temps virtuel (ms) depuis l'activation de l'étape <i> et revient à T#0ms à la désactivation. Mis à jour AVANT l'évaluation des réceptivités.",
            ),
            "SFC Receptivity: X3.t >= T#5s AND Sensor_Level_OK",
        ),
        callout_box(
            lang.tr("Write Protection & Cross-SFC Actions", "Protection en Écriture & Actions Inter-SFC"),
            lang.tr(
                "Step flags are read-only from LD, ST, and FBD. Only another SFC action (using S, R, F, or FZ targeting `<pou>.X<i>.state`) is permitted to mutate step activity across charts.",
                "Les indicateurs d'étape sont en lecture seule depuis LD, ST et FBD. Seule une action SFC (S, R, F ou FZ ciblant `<pou>.X<i>.state`) peut modifier l'état d'une étape."
            ),
            StudioTheme::ACCENT_ROSE,
        ),
    ]
    .spacing(12)
    .into()
}
