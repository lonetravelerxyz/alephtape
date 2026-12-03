use super::super::{layout, trace, Session, CELLS, DIRECTIONS, MAX_TICKS, V5, V6, V8};
use super::*;
use Direction::{Down, Left, Right, Up};

#[test]
fn v8_priority_changes_which_live_interceptor_takes_the_cutoff() {
    let cell = |x: Cell, y: Cell| y * 19 + x;
    let mut state = State::initial(V8);
    state.tick = 19;
    state.player = cell(1, 1);
    state.heading = Some(Down);
    for ghost in &mut state.ghosts[..2] {
        *ghost = Ghost {
            cell: cell(2, 3),
            action: Action::Chase,
            ready_at: 200,
        };
    }
    let baseline = Session::new("").unwrap();
    let alternate = Session::new(&hex::encode(coop::priority_netlist([1, 0, 2, 3]))).unwrap();
    assert_eq!(baseline.run().version, 8);

    // Both ghosts can get to the junction at (3, 3) before the player.
    // From the same grid cell, the elected blocker goes right and the chaser left.
    let first = state.advance(V8, &baseline.policy);
    let second = state.advance(V8, &alternate.policy);
    assert_eq!(
        (first.ghosts[0].cell, first.ghosts[1].cell),
        (cell(3, 3), cell(1, 3))
    );
    assert_eq!(
        (second.ghosts[0].cell, second.ghosts[1].cell),
        (cell(1, 3), cell(3, 3))
    );
    assert_eq!(first.player, second.player);
    assert_eq!(first.tick, second.tick);
}

#[test]
fn logo_corridors_form_one_connected_maze() {
    assert!(V3.rows.iter().all(|row| row.len() == 27));
    assert_eq!(V3.symbol(V3.player_start), b'P');
    assert!((0..2).all(|index| V3.symbol(V3.ghost(index).0) == b'G'));
    let distances = distances_from(V3, V3.player_start);
    let mut open_cells = 0;
    let mut edges = 0;
    for cell in (0..CELLS as Cell).filter(|&cell| V3.symbol(cell) != b'#') {
        assert_ne!(distances[usize::from(cell)], u16::MAX);
        let degree = DIRECTIONS
            .iter()
            .filter(|&&direction| V3.step(cell, direction).is_some())
            .count();
        assert!(degree >= 2, "dead end at {:?}", V3.position(cell));
        open_cells += 1;
        edges += degree;
    }
    assert_eq!(edges / 2 - open_cells + 1, 24);
    let start = Session::with_rules("", V3).unwrap().frame();
    assert_eq!(start.pellets.len(), 232);
    assert_eq!(start.power_pellets.len(), 4);
    assert_eq!(start.total, 236);
}

#[test]
fn score_counts_pellets_and_penalizes_elapsed_time() {
    let mut game = Session::with_rules("", V3).unwrap();
    let first = game.step(Some(Up)).unwrap();
    assert_eq!((first.points, first.score), (10, 1));
    game.advance_to(9, 9).unwrap();
    let powered = game.frame();
    assert_eq!(
        (powered.points, powered.score, powered.power_ticks),
        (114, 9, POWER_TICKS)
    );
    assert_eq!(powered.power_pellets.len(), 3);

    let mut state = State::initial(V3);
    state.remaining = [0; CELLS.div_ceil(64)];
    state.score = V3.total - 1;
    state.buffered = Some(Up);
    let last_pellet = usize::from(V3.step(V3.player_start, Up).unwrap());
    state.remaining[last_pellet / 64] = 1 << (last_pellet % 64);
    let clear = state.advance(V3, &game.policy);
    assert_eq!(clear.status, Status::Cleared);
    assert_eq!((clear.points(V3, 20), clear.score), (995, V3.total));
    assert_eq!(clear.points(V3, MAX_TICKS), 0);
}

#[test]
fn v5_doubles_the_elapsed_time_penalty_on_the_same_board() {
    let v4 = Session::with_version("", 4).unwrap();
    let mut v5 = Session::with_version("", 5).unwrap();
    assert_eq!(v5.run().version, 5);
    assert_eq!(v5.rules.rows, v4.rules.rows);
    assert_eq!(v5.rules.rewind_ticks, v4.rules.rewind_ticks);

    v5.step(Some(Right)).unwrap();
    v5.advance_to(40, 40).unwrap();
    let rewound = v5.rewind(7).unwrap();
    let mut archived_run = serde_json::to_value(v5.run()).unwrap();
    archived_run["version"] = 4.into();
    let archived = Session::from_json(&archived_run.to_string()).unwrap();
    let historical = archived.summary().unwrap();
    let current = v5.summary().unwrap();
    assert_eq!((current.tick, current.elapsed_ticks), (7, 40));
    assert_eq!(
        (current.score, current.status),
        (historical.score, historical.status)
    );
    assert_eq!(current.circuit_id, historical.circuit_id);
    assert_eq!(historical.points - current.points, 30);
    assert_eq!(rewound.points, current.points);
    assert_ne!(current.replay_digest, historical.replay_digest);
    assert_ne!(current.state_digest, historical.state_digest);
    assert_eq!(
        trace(&serde_json::to_string(v5.run()).unwrap()).unwrap(),
        trace(&archived_run.to_string()).unwrap()
    );
}

#[test]
fn v6_keeps_the_v5_board_and_time_penalty_without_clear_points() {
    let game = Session::with_version("", 6).unwrap();
    assert_eq!(game.run().version, 6);
    assert_eq!(game.rules.rows, V5.rows);
    assert_eq!(layout().rewind_step_ms, Some(500));
    let mut state = State::initial(V6);
    state.remaining = [0; CELLS.div_ceil(64)];
    state.score = V6.total - 1;
    state.collected_points = 1_240;
    state.buffered = Some(Up);
    let last_pellet = usize::from(V6.step(V6.player_start, Up).unwrap());
    state.remaining[last_pellet / 64] = 1 << (last_pellet % 64);

    let cleared = state.advance(V6, &game.policy);
    assert_eq!(cleared.status, Status::Cleared);
    assert_eq!(cleared.score, 111);
    assert_eq!(cleared.points(V6, 20), 1_220);
    assert_eq!(cleared.points(V5, 20) - cleared.points(V6, 20), 1_000);
}

#[test]
fn replay_restores_power_score_and_capture_state_but_keeps_elapsed_time() {
    let turns = [
        (0, Up),
        (9, Right),
        (33, Down),
        (42, Left),
        (47, Up),
        (50, Right),
        (52, Up),
        (55, Left),
        (57, Down),
        (58, Left),
        (59, Down),
        (60, Left),
        (61, Down),
        (62, Left),
        (64, Down),
        (70, Right),
        (72, Down),
        (73, Right),
        (74, Down),
        (75, Right),
        (76, Down),
        (77, Right),
        (82, Up),
    ];
    let mut game = Session::with_rules("", V3).unwrap();
    assert!(game.rewind(0).is_err());
    for (at, direction) in turns {
        game.advance_to(at, 87).unwrap();
        game.step(Some(direction)).unwrap();
    }
    game.advance_to(87, 87).unwrap();
    let caught = game.summary().unwrap();
    assert_eq!(
        (caught.status, caught.score, caught.points),
        (Status::Caught, 84, 955)
    );

    let caught_ghost = game.preview(25).unwrap();
    assert_eq!(caught_ghost.ghosts_eaten, 1);
    assert_eq!(caught_ghost.ghost_captures.len(), 1);
    let capture = &caught_ghost.ghost_captures[0];
    assert_eq!((capture.ghost_index, capture.points), (0, 150));
    assert_eq!(capture.position, caught_ghost.player);
    assert!(game.preview(26).unwrap().ghost_captures.is_empty());
    assert_eq!(caught_ghost.ghost_states[0].phase, GhostPhase::Respawning);
    assert_eq!(caught_ghost.ghost_states[0].ticks_remaining, RESPAWN_TICKS);

    for (index, tick, x, y) in [(0, 65, 15, 7), (1, 84, 25, 11)] {
        let predicted = game.preview(tick).unwrap();
        let warning = &predicted.ghost_states[index];
        assert_eq!(warning.phase, GhostPhase::Windup);
        assert_eq!(warning.target, Some(Position { x, y }));
        assert_eq!(warning.ticks_remaining, 2);
        assert_eq!(
            game.preview(tick + 1).unwrap().ghost_states[index].ticks_remaining,
            1
        );
        assert_eq!(
            game.preview(tick + 2).unwrap().ghosts[index],
            Position { x, y }
        );
    }
    // The jump passes through solid wall tiles on the way to its indicated landing.
    assert_eq!(V3.rows[11].as_bytes()[23], b'#');

    let branch = game.rewind(9).unwrap();
    assert_eq!((branch.tick, branch.elapsed_ticks), (9, 87));
    assert_eq!((branch.score, branch.points), (9, 55));
    assert_eq!((branch.ghosts_eaten, branch.power_ticks), (0, POWER_TICKS));
    assert_eq!(branch.power_pellets.len(), 3);
    assert!(game.preview(10).is_err());
    let branched = game.step(Some(Down)).unwrap();
    assert_eq!((branched.tick, branched.elapsed_ticks), (10, 88));
    let json = serde_json::to_string(game.run()).unwrap();
    let loaded = Session::from_json(&json).unwrap();
    assert_eq!(loaded.summary().unwrap(), game.summary().unwrap());
    assert_eq!(serde_json::to_string(loaded.run()).unwrap(), json);
    assert!(Session::from_json(&json.replace("\"to_tick\":9", "\"to_tick\":87")).is_err());
}
