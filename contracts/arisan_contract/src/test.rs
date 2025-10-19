#![cfg(test)]
use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

use crate::{ArisanContract, ArisanContractClient};

fn create_test_environment() -> Env {
    let env = Env::default();
    env.mock_all_auths();
    env
}

fn create_test_addresses(env: &Env, count: u32) -> Vec<Address> {
    let mut addresses = Vec::new(&env);
    for _i in 0..count {
        addresses.push_back(Address::generate(env));
    }
    addresses
}

#[test]
fn test_init_arisan() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let members = create_test_addresses(&env, 3);
    let round_count = 3;
    let due_amount = 10000000;

    // Initialize arisan
    let arisan_id = client.init(&owner, &members, &round_count, &due_amount);

    // Verify arisan ID is 1
    assert_eq!(arisan_id, 1);

    // Verify arisan data is stored correctly
    let (stored_owner, stored_members, stored_round_count, stored_due_amount, total_pool, is_active) = 
        client.get_arisan(&arisan_id);

    assert_eq!(stored_owner, owner);
    assert_eq!(stored_members.len(), 3);
    assert_eq!(stored_round_count, round_count);
    assert_eq!(stored_due_amount, due_amount);
    assert_eq!(total_pool, 0); // total_pool starts at 0
    assert_eq!(is_active, true);

    // Verify arisan count is updated
    let count = client.get_arisan_count();
    assert_eq!(count, 1);
}

#[test]
fn test_pay_due() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let members = create_test_addresses(&env, 3);
    let round_count = 3;
    let due_amount = 10000000;

    // Create arisan
    let arisan_id = client.init(&owner, &members, &round_count, &due_amount);

    // Pay dues for round 1
    client.pay_due(&arisan_id, &1, &due_amount);

    // Verify payment status is true
    let payment_status = client.get_payment_status(&arisan_id, &1);
    assert_eq!(payment_status, true);

    // Check total_pool is updated correctly
    let (_, _, _, _, total_pool, _) = client.get_arisan(&arisan_id);
    assert_eq!(total_pool, due_amount);
}

#[test]
fn test_draw_winner() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let members = create_test_addresses(&env, 3);
    let round_count = 3;
    let due_amount = 10000000;

    // Create arisan
    let arisan_id = client.init(&owner, &members, &round_count, &due_amount);

    // Pay dues for round 1
    client.pay_due(&arisan_id, &1, &due_amount);

    // Draw winner with random seed
    let seed = 12345;
    let winner = client.draw_winner(&arisan_id, &1, &seed);

    // Verify winner is one of the members
    let (_, stored_members, _, _, _, _) = client.get_arisan(&arisan_id);
    let mut is_valid_winner = false;
    for i in 0..stored_members.len() {
        if stored_members.get(i).unwrap() == winner {
            is_valid_winner = true;
            break;
        }
    }
    assert!(is_valid_winner);

    // Check winner data is stored correctly
    let (round, winner_addr, timestamp, is_released) = client.get_winner(&arisan_id, &1);
    assert_eq!(round, 1);
    assert_eq!(winner_addr, winner);
    assert_eq!(is_released, false); // initially not released
    // Note: timestamp might be 0 in test environment
}

#[test]
fn test_release_to_winner() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let members = create_test_addresses(&env, 3);
    let round_count = 3;
    let due_amount = 10000000;

    // Create arisan
    let arisan_id = client.init(&owner, &members, &round_count, &due_amount);

    // Pay dues for round 1
    client.pay_due(&arisan_id, &1, &due_amount);

    // Draw winner
    let winner = client.draw_winner(&arisan_id, &1, &12345);

    // Release to winner
    client.release_to_winner(&arisan_id, &1);

    // Verify winner is marked as released
    let (round, winner_addr, timestamp, is_released) = client.get_winner(&arisan_id, &1);
    assert_eq!(round, 1);
    assert_eq!(winner_addr, winner);
    assert_eq!(is_released, true);
    // Note: timestamp might be 0 in test environment
}

#[test]
fn test_get_arisan_count() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    // Start with count 0
    let initial_count = client.get_arisan_count();
    assert_eq!(initial_count, 0);

    let owner = Address::generate(&env);
    let members = create_test_addresses(&env, 2);

    // Create first arisan
    let arisan_id_1 = client.init(&owner, &members, &2, &10000000);
    let count_1 = client.get_arisan_count();
    assert_eq!(count_1, 1);
    assert_eq!(arisan_id_1, 1);

    // Create second arisan
    let arisan_id_2 = client.init(&owner, &members, &3, &15000000);
    let count_2 = client.get_arisan_count();
    assert_eq!(count_2, 2);
    assert_eq!(arisan_id_2, 2);
}

#[test]
fn test_complete_arisan_lifecycle() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);
    let members = create_test_addresses(&env, 3);
    let round_count = 3;
    let due_amount = 10000000;

    // Create arisan with 3 rounds
    let arisan_id = client.init(&owner, &members, &round_count, &due_amount);

    // Complete all rounds: pay → draw → release
    for round in 1..=round_count {
        // Pay dues
        client.pay_due(&arisan_id, &round, &due_amount);

        // Verify payment status
        let payment_status = client.get_payment_status(&arisan_id, &round);
        assert_eq!(payment_status, true);

        // Draw winner
        let seed = round as u64 * 1000;
        let winner = client.draw_winner(&arisan_id, &round, &seed);

        // Verify winner data
        let (winner_round, winner_addr, _, is_released) = client.get_winner(&arisan_id, &round);
        assert_eq!(winner_round, round);
        assert_eq!(winner_addr, winner);
        assert_eq!(is_released, false);

        // Release to winner
        client.release_to_winner(&arisan_id, &round);

        // Verify winner is marked as released
        let (_, _, _, is_released_after) = client.get_winner(&arisan_id, &round);
        assert_eq!(is_released_after, true);
    }

    // Verify final total pool
    let (_, _, _, _, total_pool, _) = client.get_arisan(&arisan_id);
    assert_eq!(total_pool, due_amount * round_count as i128);
}

#[test]
fn test_multiple_arisan_groups() {
    let env = create_test_environment();
    let contract_id = env.register_contract(None, ArisanContract);
    let client = ArisanContractClient::new(&env, &contract_id);

    let owner = Address::generate(&env);

    // Create 3 different arisan groups
    let members_1 = create_test_addresses(&env, 2);
    let members_2 = create_test_addresses(&env, 3);
    let members_3 = create_test_addresses(&env, 4);

    let arisan_id_1 = client.init(&owner, &members_1, &2, &10000000);
    let arisan_id_2 = client.init(&owner, &members_2, &3, &15000000);
    let arisan_id_3 = client.init(&owner, &members_3, &4, &20000000);

    // Verify IDs are sequential (1, 2, 3)
    assert_eq!(arisan_id_1, 1);
    assert_eq!(arisan_id_2, 2);
    assert_eq!(arisan_id_3, 3);

    // Test operations on different groups
    client.pay_due(&arisan_id_1, &1, &10000000);
    client.pay_due(&arisan_id_2, &1, &15000000);
    client.pay_due(&arisan_id_3, &1, &20000000);

    // Verify isolation between groups
    let payment_status_1 = client.get_payment_status(&arisan_id_1, &1);
    let payment_status_2 = client.get_payment_status(&arisan_id_2, &1);
    let payment_status_3 = client.get_payment_status(&arisan_id_3, &1);

    assert_eq!(payment_status_1, true);
    assert_eq!(payment_status_2, true);
    assert_eq!(payment_status_3, true);

    // Verify no cross-contamination
    let payment_status_1_round_2 = client.get_payment_status(&arisan_id_1, &2);
    assert_eq!(payment_status_1_round_2, false);

    // Verify arisan count
    let final_count = client.get_arisan_count();
    assert_eq!(final_count, 3);
}