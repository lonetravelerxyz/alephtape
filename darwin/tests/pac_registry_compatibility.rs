use darwin_core::arcade::league::{policy, proof, table_from_netlist};
use sha2::{Digest, Sha256};

#[test]
fn all_pac_policy_bytes_and_ids_match_the_registry_vector() {
    let mut digest = [0u8; 32];
    for table in u8::MIN..=u8::MAX {
        let output = policy(table).expect("all Pac policies must compile");
        let netlist = hex::decode(output.netlist).unwrap();
        assert_eq!(table_from_netlist(&netlist).unwrap(), table);
        let id = hex::decode(output.id).unwrap();
        digest = Sha256::new()
            .chain_update(digest)
            .chain_update([table])
            .chain_update((netlist.len() as u16).to_be_bytes())
            .chain_update(&netlist)
            .chain_update(id)
            .finalize()
            .into();
    }
    assert_eq!(
        hex::encode(digest),
        "56444806524e6336174cd28f6e847e188b2cf9db82705ee64399eed91055ad8e"
    );
}

#[test]
fn canonical_pac_policies_produce_a_registry_bound_evolution_journal() {
    let incumbent = policy(0).unwrap();
    let candidate = policy(0x20).unwrap();
    let input = serde_json::json!({
        "chain_id": 31337,
        "registry": "0x1111111111111111111111111111111111111111",
        "round_id": 1,
        "incumbent": incumbent.netlist,
        "candidate": candidate.netlist,
        "seed": format!("0x{:064x}", 5),
    });
    let journal =
        proof::evolution(&input.to_string()).expect("the Pac guest must accept both policies");
    assert_eq!(journal.len(), 9 * 32);
    assert_eq!(
        hex::encode(&journal[0..32]),
        "f05c234219fb074b83ce0d0b9a91fbc736fd8dac8a6947eeb2ff5cfbe598e521"
    );
    assert_eq!(&journal[4 * 32..5 * 32], hex::decode(incumbent.id).unwrap());
    assert_eq!(&journal[5 * 32..6 * 32], hex::decode(candidate.id).unwrap());
    assert_eq!(journal[7 * 32 - 1], 5);
}
