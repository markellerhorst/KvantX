//! Project state, provenance and audit entries of the application model.

mod common;

use common::{add, app, targets};
use kvantx::app::Kind;
use kvantx::domain::types::ImportRoute;
use kvantx::formats::project::ProjectFile;
use kvantx::support::audit;

#[test]
fn project_round_trip_keeps_manual_integration_and_its_reason() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.samples[0].kind = Kind::Standard;
    a.samples[0].cells[0].conc = 5.0;
    a.reason = "baseline drift under the peak".into();
    a.apply_edit(0, 0, 4.9, 5.1);
    a.commit(0, 0);
    let pf = a.project_file();
    let back = ProjectFile::from_json(&pf.to_json().unwrap()).unwrap();
    assert_eq!(pf, back);
    assert!(back.samples[0].cells[0].manual);
    assert_eq!(
        back.samples[0].cells[0].reason,
        "baseline drift under the peak"
    );
    let mut b = app();
    b.apply_params(&back.params);
    assert_eq!(
        b.settings, a.settings,
        "all analysis settings travel with the project"
    );
}

#[test]
fn concentrations_and_the_import_route_survive_a_project_round_trip() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.samples[0].cells[0].conc = 7.5;
    let back = ProjectFile::from_json(&a.project_file().to_json().unwrap()).unwrap();
    assert_eq!(back.samples[0].cells[0].conc, 7.5);
    assert_eq!(back.samples[0].import.route, ImportRoute::Conversion);
    assert_eq!(back.samples[0].import.detail, "synthetic test run");
    assert_eq!(
        back.samples[0].raw_sha256,
        "0".repeat(64),
        "the hash of the input file is kept"
    );
}

#[test]
fn manual_integration_is_audited_with_old_and_new_values() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.reason = "test".into();
    a.apply_edit(0, 0, 4.8, 5.2);
    a.commit(0, 0);
    assert!(
        a.audit
            .recent
            .iter()
            .any(|l| l.contains("MANUAL_INTEGRATION") && l.contains("reason=test"))
    );
    assert!(audit::verify_text(&a.audit.as_text()).is_ok());
}

/// An application with a few audit entries, and its project.
fn with_trail() -> (kvantx::app::App, ProjectFile) {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.audit.log("TEST", "one");
    a.audit.log("TEST", "two");
    let pf = a.project_file();
    (a, pf)
}

#[test]
fn processing_history_round_trips_inside_the_project() {
    let (a, pf) = with_trail();
    let restored = ProjectFile::from_json(&pf.to_json().unwrap()).unwrap();
    assert_eq!(restored.history, a.audit.recent);
    assert_eq!(restored.audit.entries, restored.history.len() as u64);
    assert_eq!(
        audit::verify_text(&restored.history.join("\n")).unwrap(),
        restored.history.len()
    );
    let mut resumed = audit::Audit::from_lines(restored.history);
    resumed.log("TEST", "continued");
    assert_eq!(
        audit::verify_text(&resumed.as_text()).unwrap(),
        pf.audit.entries as usize + 1
    );
}

#[test]
fn a_reason_can_be_given_after_the_boundaries_were_changed_and_survives_the_project() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.reason.clear();
    a.apply_edit(0, 0, 4.9, 5.1);
    a.commit(0, 0);
    assert_eq!(a.samples[0].cells[0].reason, "", "no reason was given yet");
    a.reason = "shoulder on the right".into();
    a.set_reason(0, 0);
    assert_eq!(a.samples[0].cells[0].reason, "shoulder on the right");
    assert!(
        a.audit
            .recent
            .iter()
            .any(|l| l.contains("MANUAL_REASON") && l.contains("shoulder on the right"))
    );
    let back = ProjectFile::from_json(&a.project_file().to_json().unwrap()).unwrap();
    assert_eq!(back.samples[0].cells[0].reason, "shoulder on the right");
    a.undo();
    assert_eq!(
        a.samples[0].cells[0].reason, "",
        "changing a reason can be undone"
    );
}

#[test]
fn a_reason_is_only_stored_for_manual_boundaries() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.reason = "not manual".into();
    a.set_reason(0, 0);
    assert_eq!(a.samples[0].cells[0].reason, "");
    a.set_reason(9, 9); // out of range: ignored
}

#[test]
fn a_reason_can_be_given_after_the_boundaries_changed_and_is_audited_stored_and_undoable() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    a.reason = "text for a file that is not manual yet".into();
    a.set_reason(0, 0);
    assert_eq!(
        a.samples[0].cells[0].reason, "",
        "automatic boundaries have no reason"
    );
    a.reason.clear();
    a.apply_edit(0, 0, 4.9, 5.1);
    a.commit(0, 0);
    assert_eq!(a.samples[0].cells[0].reason, "");
    a.reason = "  late reason  ".into();
    a.set_reason(0, 0);
    assert_eq!(a.samples[0].cells[0].reason, "late reason");
    assert!(
        a.audit
            .recent
            .iter()
            .any(|l| l.contains("MANUAL_REASON") && l.contains("reason=late reason"))
    );
    let back = ProjectFile::from_json(&a.project_file().to_json().unwrap()).unwrap();
    assert_eq!(back.samples[0].cells[0].reason, "late reason");
    let steps = a.history_lens();
    a.set_reason(0, 0);
    assert_eq!(
        a.history_lens(),
        steps,
        "an unchanged reason is no new step"
    );
    a.undo();
    assert_eq!(a.samples[0].cells[0].reason, "");
}

#[test]
fn the_reason_box_follows_the_selected_cell() {
    let mut a = app();
    targets(&mut a);
    add(&mut a, 0, 0.0, 1.0);
    add(&mut a, 1, 0.0, 1.0);
    a.reason = "reason of file 0".into();
    a.apply_edit(0, 0, 4.9, 5.1);
    a.commit(0, 0);
    a.sync_reason_box(0, 0);
    assert_eq!(
        a.reason, "reason of file 0",
        "a manual cell shows its stored reason"
    );
    a.sync_reason_box(1, 0);
    assert_eq!(a.reason, "", "automatic boundaries: the box is blank");
    a.reason = "typed before the change".into();
    a.sync_reason_box(1, 0);
    assert_eq!(
        a.reason, "typed before the change",
        "text typed for the same cell is kept"
    );
    a.apply_edit(1, 0, 4.8, 5.2);
    a.sync_reason_box(1, 0);
    assert_eq!(
        a.reason, "typed before the change",
        "it survives the cell becoming manual"
    );
    a.commit(1, 0);
    assert_eq!(a.samples[1].cells[0].reason, "typed before the change");
    a.sync_reason_box(0, 0);
    assert_eq!(
        a.reason, "reason of file 0",
        "switching back loads the stored reason again"
    );
    a.sync_reason_box(1, 0);
    assert_eq!(a.reason, "typed before the change");
    a.samples[1].cells[0].manual = false;
    a.sync_reason_box(1, 0);
    assert_eq!(a.reason, "", "back to automatic boundaries clears the box");
}
