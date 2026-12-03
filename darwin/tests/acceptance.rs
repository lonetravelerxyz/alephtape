use std::process::Command;

use darwin_core::{arcade, evolution, probe, replay};

const ESCAPE: &str = include_str!("fixtures/escape.json");
const COMPARE: &str = include_str!("fixtures/compare.json");
const ARCADE_ESCAPE: &str = include_str!("fixtures/arcade-escape.json");

#[test]
fn rewinds_after_capture_and_clears_the_same_map() {
    let receipt = replay::run(ESCAPE).unwrap();
    assert_eq!(receipt, replay::run(ESCAPE).unwrap());
    assert_eq!(receipt.score, 3);
    assert_eq!(receipt.tick, 7);
    assert_eq!(receipt.status, replay::Status::Cleared);
    assert_eq!(
        receipt.state_digest,
        "c65f8dea8f4c4039e1c38e1a626db0c9d27c8f41fef093807617627f9644e90e"
    );
    assert_eq!(
        receipt.replay_digest,
        "89518cdc4185ba79462ab667a02b29815eb014a3d1e9f64eb95c61070dc3aabb"
    );
}

#[test]
fn rejects_rewinding_to_the_capture_tick() {
    let invalid = ESCAPE.replace("\"to_tick\": 2", "\"to_tick\": 3");
    assert_eq!(
        replay::run(&invalid).unwrap_err().0,
        "rewind needs an earlier checkpoint"
    );
}

#[test]
fn challenger_passes_every_xor_case_and_binds_the_seed() {
    let receipt = probe::run(COMPARE).unwrap();
    assert_eq!((receipt.incumbent_score, receipt.candidate_score), (3, 4));
    let changed = COMPARE.replace(&format!("{}02", "00".repeat(31)), &"00".repeat(32));
    assert_ne!(receipt.journal(), probe::run(&changed).unwrap().journal());
}

#[test]
fn proof_journal_pins_the_round_and_stays_compatible_with_registry_abi() {
    let input = include_str!("fixtures/evolution.json");
    let words = darwin_core::evolution::evaluate(input).unwrap();
    assert_eq!(words.len(), 9 * 32);
    assert_eq!(
        hex::encode(&words[..32]),
        "63daa5b7a9c564a6f0ca7bf5c3af6441fcfa9e1c246fdbef247c0b74601c72e5"
    );
    assert_eq!(words[7 * 32 - 1], 4);
    assert_eq!((words[8 * 32 - 1], words[9 * 32 - 1]), (0, 1));
}

#[test]
fn tapeman_evolution_command_accepts_the_legacy_name() {
    let fixture = "tests/fixtures/pac-local-round.json";
    let round = include_str!("fixtures/pac-local-round.json");
    let expected = hex::encode(arcade::league::proof::evolution(round).unwrap());

    for binary in [
        env!("CARGO_BIN_EXE_alephtape"),
        env!("CARGO_BIN_EXE_darwin"),
    ] {
        let help = Command::new(binary).arg("--help").output().unwrap();
        assert!(help.status.success());
        let help = String::from_utf8(help.stdout).unwrap();
        assert!(help.contains("tapeman-evolution"));
        assert!(!help.contains("pac-evolution"));

        for name in ["tapeman-evolution", "pac-evolution"] {
            let output = Command::new(binary)
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .args([name, fixture])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{binary} {name}: {:?}",
                output.stderr
            );
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                format!("{expected}\n")
            );
        }
    }
}

#[test]
fn arcade_replay_binds_the_capture_branch_and_clears() {
    let input = ARCADE_ESCAPE;
    let journal = probe::public_output(probe::Sample::Arcade, input).unwrap();
    assert_eq!(&journal[..8], b"REPLAY02");
    let result: serde_json::Value = serde_json::from_slice(&journal[8..]).unwrap();
    assert_eq!(result["score"], 16);
    assert_eq!(result["status"], "cleared");
    assert_eq!(result["tick"], 78);
    assert_eq!(result["elapsed_ticks"], 115);
    assert_eq!(
        result["state_digest"],
        "8716494811cb1caf975d0d51f9be905ff95268661cb95e5870b8521ffe19b4b4"
    );
    assert_eq!(
        result["replay_digest"],
        "07840a04695c5805c5d0f076d1f7900ab4beb892bfb6381472fb7641894bb7f7"
    );

    let invalid = input.replace("\"to_tick\": 0", "\"to_tick\": 37");
    assert!(arcade::Session::from_json(&invalid).is_err());
    let mut changed: serde_json::Value = serde_json::from_str(input).unwrap();
    changed["circuit"] = serde_json::json!("00000000000000");
    let new_result = probe::public_output(probe::Sample::Arcade, &changed.to_string());
    assert_ne!(new_result.ok().as_deref(), Some(journal.as_slice()));
}

#[test]
fn arcade_buffers_a_turn_until_the_next_open_crossing() {
    let mut game = arcade::Session::new(0, "00000002000002").unwrap();
    game.step(Some(arcade::Direction::Right)).unwrap();
    let queued = serde_json::to_value(game.step(Some(arcade::Direction::Up)).unwrap()).unwrap();
    assert_eq!(queued["player"], serde_json::json!({ "x": 3, "y": 11 }));
    let connected = serde_json::to_value(game.step(None).unwrap()).unwrap();
    assert_eq!(connected["player"], serde_json::json!({ "x": 4, "y": 11 }));
    game.step(None).unwrap();
    let turned = serde_json::to_value(game.step(None).unwrap()).unwrap();
    assert_eq!(turned["player"], serde_json::json!({ "x": 5, "y": 10 }));
    assert_eq!(turned["heading"], "up");
}

#[test]
fn arcade_evolution_binds_the_distinct_domain_and_capture_scores() {
    let input = include_str!("fixtures/arcade-evolution.json");
    let journal = evolution::evaluate_arcade(input).unwrap();
    assert_eq!(journal.len(), 9 * 32);
    assert_eq!(
        hex::encode(&journal[..32]),
        "3711c006deaa40a466ab0a9c4b6573be3d9cddd061f008f344fc42729be00e92"
    );
    assert_eq!((journal[8 * 32 - 1], journal[9 * 32 - 1]), (6, 7));
    assert_ne!(journal, evolution::evaluate(input).unwrap());
}
