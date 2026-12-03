use super::*;
use Direction::{Left, Right, Up};

#[test]
fn v6_branches_at_half_second_checkpoints_only_after_a_finish() {
    let mut game = Session::with_version("", 6).unwrap();
    game.step(Some(Right)).unwrap();
    game.advance_to(19, 19).unwrap();
    assert!(game.rewind(17).is_err());
    while game.current().status == Status::Running {
        game.step(None).unwrap();
    }
    let finish = game.summary().unwrap();
    assert_eq!(finish.status, Status::Caught);
    for tick in [2, 4, 6, 8, 14, 16, finish.tick] {
        assert!(game.rewind(tick).is_err());
    }
    assert_eq!(game.summary().unwrap(), finish);

    let old_json = serde_json::to_string(game.run()).unwrap();
    for tick in [0, 3, 7, 10, 13, 17] {
        let mut candidate = Session::from_json(&old_json).unwrap();
        let preview = candidate.preview(tick).unwrap();
        let resumed = candidate.rewind(tick).unwrap();
        assert_eq!(preview.player, resumed.player);
        assert_eq!(resumed.status, Status::Running);
        assert_eq!(
            (resumed.tick, resumed.elapsed_ticks),
            (tick, finish.elapsed_ticks)
        );
    }

    game.rewind(17).unwrap();
    assert!(game.rewind(7).is_err());
    while game.current().status == Status::Running {
        game.step(None).unwrap();
    }
    game.rewind(7).unwrap();
    game.step(Some(Left)).unwrap();
    let input = serde_json::to_string(game.run()).unwrap();
    let restored = Session::from_json(&input).unwrap();
    assert_eq!(restored.summary().unwrap(), game.summary().unwrap());
    assert!(Session::from_json(&input.replace("\"to_tick\":17", "\"to_tick\":16")).is_err());
    let route = trace(&input).unwrap();
    assert_eq!(route.rewinds, 2);
    assert_eq!(route.branches[0].end, finish.tick);
    assert_eq!(route.branches[1].parent, Some(0));
    assert_eq!(route.branches[1].start, 17);
    assert_eq!(route.branches[2].parent, Some(0));
    assert_eq!((route.branches[2].start, route.branches[2].end), (7, 8));

    let upgraded = Session::from_json(&input.replace("\"version\":6", "\"version\":7")).unwrap();
    assert_eq!(upgraded.trace(), route);
    assert_eq!(upgraded.checkpoints, game.checkpoints);
    assert_eq!(upgraded.run.elapsed_ticks, game.run.elapsed_ticks);
}

#[test]
fn v7_returns_repeatedly_to_active_and_archived_checkpoints() {
    let mut game = Session::with_version("", 7).unwrap();
    assert_eq!(game.run().version, 7);
    game.step(Some(Right)).unwrap();
    game.advance_to(20, 20).unwrap();
    let original = game.checkpoints.clone();
    assert!(game.return_to(20, None).is_err());
    game.return_to(7, None).unwrap();
    game.step(Some(Left)).unwrap();
    let alternate = game.checkpoints.clone();
    assert_ne!(alternate[8], original[8]);

    let preview = game.preview_branch(17, 0).unwrap();
    assert_eq!(preview.elapsed_ticks, 17);
    let restored = game.return_to(17, Some(0)).unwrap();
    assert_eq!(restored.player, preview.player);
    assert_eq!(restored.elapsed_ticks, 21);
    assert_eq!(game.checkpoints, original[..=17]);
    assert!(game.return_to(8, Some(8)).is_err());
    assert!(game.return_to(6, Some(1)).is_err());

    let restored = game.return_to(8, Some(1)).unwrap();
    assert_eq!(restored.elapsed_ticks, 21);
    assert_eq!(game.checkpoints, alternate);
    assert_eq!(game.trace().branches[3].parent, Some(1));
    // Returning to an ancestor of the active branch works without taking another step.
    game.return_to(3, None).unwrap();
    assert_eq!(game.checkpoints, original[..=3]);
    assert_eq!(game.trace().branches[4].parent, Some(0));

    let replay = serde_json::to_string(game.run()).unwrap();
    let verified = Session::from_json(&replay).unwrap();
    assert_eq!(verified.summary().unwrap(), game.summary().unwrap());
    assert_eq!(verified.trace(), game.trace());
    assert!(Session::from_json(&replay.replace("\"version\":7", "\"version\":6")).is_err());
}

#[test]
fn v7_cannot_return_to_a_terminal_checkpoint() {
    let mut game = Session::with_version("", 7).unwrap();
    game.step(Some(Right)).unwrap();
    while game.current().status == Status::Running {
        game.step(None).unwrap();
    }
    let end = game.current().tick;
    assert!(game.return_to(end, None).is_err());
    game.return_to(0, None).unwrap();
    assert_eq!(game.preview_branch(end, 0).unwrap().status, Status::Caught);
    assert!(game.return_to(end, Some(0)).is_err());
    assert!(game.return_to(end - 1, Some(0)).is_ok());
}

#[test]
fn empty_and_explicit_baseline_are_canonical() {
    let baseline = Session::with_rules("", V3).unwrap().summary().unwrap();
    let explicit = Session::with_rules(&layout_for(3).unwrap().default_circuit, V3)
        .unwrap()
        .summary()
        .unwrap();
    assert_eq!(baseline, explicit);
    assert_ne!(
        baseline.circuit_id,
        Session::with_rules("00000000000000", V3)
            .unwrap()
            .summary()
            .unwrap()
            .circuit_id
    );
    assert!(Session::new("00000000000005").is_err());
    let input =
        r#"{"version":3,"map":"tapeout-logo-v1","circuit":"","elapsed_ticks":0,"events":[]}"#;
    assert_eq!(
        Session::from_json(input).unwrap().summary().unwrap(),
        baseline
    );
    assert!(Session::from_json(&input.replace("\"version\":3", "\"version\":2")).is_err());
}

#[test]
fn compact_tunnel_and_paused_rewind_replay() {
    let west = 7 * 19;
    let east = west + 18;
    assert_eq!(V4.step(west, Left), Some(east));
    assert_eq!(V4.step(east, Right), Some(west));
    assert_eq!(V4.step(west, Up), None);

    let mut game = Session::with_version("", 5).unwrap();
    game.step(Some(Right)).unwrap();
    game.advance_to(40, 40).unwrap();
    assert_eq!(game.frame().ghost_states[2].phase, GhostPhase::Dormant);
    assert!(game.rewind(6).is_err());
    let restored = game.rewind(7).unwrap();
    assert_eq!(
        (restored.tick, restored.elapsed_ticks, restored.total),
        (7, 40, 111)
    );
    let loaded = Session::from_json(&serde_json::to_string(game.run()).unwrap()).unwrap();
    assert_eq!(loaded.summary().unwrap(), game.summary().unwrap());
}

#[test]
fn trace_attaches_to_the_owner_of_the_restored_checkpoint() {
    let mut game = Session::with_version("", 5).unwrap();
    game.step(Some(Right)).unwrap();
    game.advance_to(40, 40).unwrap();
    game.rewind(7).unwrap();
    game.advance_to(78, 78).unwrap();
    game.rewind(12).unwrap();
    game.rewind(0).unwrap();
    game.step(Some(Left)).unwrap();

    let input = serde_json::to_string(game.run()).unwrap();
    let trace = trace(&input).unwrap();
    assert_eq!(trace.rewinds, 3);
    let spans: Vec<_> = trace
        .branches
        .iter()
        .map(|branch| (branch.id, branch.parent, branch.start, branch.end))
        .collect();
    assert_eq!(
        spans,
        [
            (0, None, 0, 40),
            (1, Some(0), 7, 45),
            (2, Some(1), 12, 12),
            (3, Some(0), 0, 1),
        ]
    );
}

#[test]
fn trace_rejects_invalid_events_and_preserves_inherited_fork_ticks() {
    let mut game = Session::with_version("", 5).unwrap();
    game.step(Some(Right)).unwrap();
    game.advance_to(40, 40).unwrap();
    let linear = trace(&serde_json::to_string(game.run()).unwrap()).unwrap();
    assert_eq!(linear.rewinds, 0);
    assert_eq!(linear.branches[0].end, 40);

    game.rewind(7).unwrap();
    game.advance_to(73, 73).unwrap();
    game.rewind(7).unwrap();
    let input = serde_json::to_string(game.run()).unwrap();
    let fork = trace(&input).unwrap();
    assert_eq!(fork.branches[2].parent, Some(0));
    assert_eq!((fork.branches[2].start, fork.branches[2].end), (7, 7));
    assert!(trace(&input.replace("\"to_tick\":7", "\"to_tick\":6")).is_err());
}
