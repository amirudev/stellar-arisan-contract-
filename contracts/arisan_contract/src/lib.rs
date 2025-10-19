#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracterror, Env, Address, Vec, Symbol, 
    symbol_short, panic_with_error
};

#[contracterror]
#[repr(u32)]
pub enum Error {
    InvalidInput = 1,      // Empty members list
    InvalidAmount = 2,     // Zero amounts
    NotFound = 3,          // Invalid arisan ID
    InvalidRound = 4,      // Out of bounds rounds
    AlreadyPaid = 5,       // Double payment prevention
    NotAllPaid = 6,        // Winner draw validation
    AlreadyDrawn = 7,      // Duplicate winner prevention
    NotDrawn = 8,          // Release validation
    AlreadyReleased = 9,   // Double release prevention
}

#[contract]
pub struct ArisanContract;

// Storage keys (max 9 characters)
const CNT: Symbol = symbol_short!("CNT");           // Arisan count
const ARISAN: Symbol = symbol_short!("ARISAN");     // Arisan data
const PAYMENT: Symbol = symbol_short!("PAYMENT");   // Payment records
const WINNER: Symbol = symbol_short!("WINNER");     // Winner data

#[contractimpl]
impl ArisanContract {
    /// Initialize a new arisan with members, round count, and due amount
    pub fn init(
        env: Env,
        owner: Address,
        members: Vec<Address>,
        round_count: u32,
        due_amount: i128,
    ) -> Result<u32, Error> {
        // Validate inputs
        if members.len() == 0 {
            return Err(Error::InvalidInput);
        }
        if round_count == 0 || due_amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        // Get current arisan count
        let current_count: u32 = env.storage().instance().get(&CNT).unwrap_or(0);
        let new_arisan_id = current_count + 1;

        // Store arisan data: (owner, members, round_count, due_amount, total_pool, is_active)
        let arisan_data = (
            owner,
            members,
            round_count,
            due_amount,
            0i128, // total_pool starts at 0
            true,  // is_active
        );
        
        env.storage().instance().set(&(ARISAN, new_arisan_id), &arisan_data);
        
        // Update arisan count
        env.storage().instance().set(&CNT, &new_arisan_id);

        Ok(new_arisan_id)
    }

    /// Pay dues for a specific round
    pub fn pay_due(
        env: Env,
        arisan_id: u32,
        round: u32,
        amount: i128,
    ) -> Result<(), Error> {
        // Get arisan data
        let arisan_data = env.storage().instance().get(&(ARISAN, arisan_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotFound));

        let (owner, members, round_count, due_amount, total_pool, is_active): 
            (Address, Vec<Address>, u32, i128, i128, bool) = arisan_data;

        // Validate round
        if round < 1 || round > round_count {
            return Err(Error::InvalidRound);
        }

        // Validate amount
        if amount != due_amount {
            return Err(Error::InvalidAmount);
        }

        // Check if payment already exists for this round
        let payment_key = (PAYMENT, arisan_id, round);
        if env.storage().instance().has(&payment_key) {
            return Err(Error::AlreadyPaid);
        }

        // Record payment: (round, amount, timestamp)
        let payment_data = (round, amount, env.ledger().timestamp());
        env.storage().instance().set(&payment_key, &payment_data);

        // Update total_pool and store updated arisan data
        let new_total_pool = total_pool + amount;
        let updated_arisan_data = (owner, members, round_count, due_amount, new_total_pool, is_active);
        env.storage().instance().set(&(ARISAN, arisan_id), &updated_arisan_data);

        Ok(())
    }

    /// Draw winner for a specific round
    pub fn draw_winner(
        env: Env,
        arisan_id: u32,
        round: u32,
        seed: u64,
    ) -> Result<Address, Error> {
        // Get arisan data
        let arisan_data = env.storage().instance().get(&(ARISAN, arisan_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotFound));

        let (owner, members, round_count, due_amount, total_pool, is_active): 
            (Address, Vec<Address>, u32, i128, i128, bool) = arisan_data;

        // Validate round
        if round < 1 || round > round_count {
            return Err(Error::InvalidRound);
        }

        // Check if winner already drawn for this round
        let winner_key = (WINNER, arisan_id, round);
        if env.storage().instance().has(&winner_key) {
            return Err(Error::AlreadyDrawn);
        }

        // Verify all members have paid for this round
        for _i in 0..members.len() {
            let payment_key = (PAYMENT, arisan_id, round);
            if !env.storage().instance().has(&payment_key) {
                return Err(Error::NotAllPaid);
            }
        }

        // Generate random winner using seed and member count
        let member_count = members.len() as u32;
        let winner_index = (seed as u32) % member_count;
        let winner = members.get(winner_index).unwrap();

        // Store winner data: (round, winner, timestamp, is_released)
        let winner_data = (round, winner.clone(), env.ledger().timestamp(), false);
        env.storage().instance().set(&winner_key, &winner_data);

        Ok(winner)
    }

    /// Release funds to the winner
    pub fn release_to_winner(
        env: Env,
        arisan_id: u32,
        round: u32,
    ) -> Result<(), Error> {
        // Get arisan data
        let arisan_data = env.storage().instance().get(&(ARISAN, arisan_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotFound));

        let (_owner, members, round_count, due_amount, _total_pool, _is_active): 
            (Address, Vec<Address>, u32, i128, i128, bool) = arisan_data;

        // Validate round
        if round < 1 || round > round_count {
            return Err(Error::InvalidRound);
        }

        // Get winner data
        let winner_key = (WINNER, arisan_id, round);
        let winner_data = env.storage().instance().get(&winner_key)
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotDrawn));

        let (round_num, winner, timestamp, is_released): (u32, Address, u64, bool) = winner_data;

        // Check if already released
        if is_released {
            return Err(Error::AlreadyReleased);
        }

        // Calculate amount per round (due_amount)
        let release_amount = due_amount * members.len() as i128;

        // Mark winner as released
        let updated_winner_data = (round_num, winner.clone(), timestamp, true);
        env.storage().instance().set(&winner_key, &updated_winner_data);

        // Emit event
        env.events().publish(
            (symbol_short!("released"), symbol_short!("arisan")),
            (arisan_id, round, winner, release_amount),
        );

        Ok(())
    }

    /// Get arisan data
    pub fn get_arisan(
        env: Env,
        arisan_id: u32,
    ) -> Result<(Address, Vec<Address>, u32, i128, i128, bool), Error> {
        let arisan_data = env.storage().instance().get(&(ARISAN, arisan_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotFound));

        let (owner, members, round_count, due_amount, total_pool, is_active): 
            (Address, Vec<Address>, u32, i128, i128, bool) = arisan_data;

        Ok((owner, members, round_count, due_amount, total_pool, is_active))
    }

    /// Get payment status for a specific arisan and round
    pub fn get_payment_status(
        env: Env,
        arisan_id: u32,
        round: u32,
    ) -> bool {
        let payment_key = (PAYMENT, arisan_id, round);
        env.storage().instance().has(&payment_key)
    }

    /// Get winner data for a specific arisan and round
    pub fn get_winner(
        env: Env,
        arisan_id: u32,
        round: u32,
    ) -> Result<(u32, Address, u64, bool), Error> {
        let winner_key = (WINNER, arisan_id, round);
        let winner_data = env.storage().instance().get(&winner_key)
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotFound));

        let (round_num, winner, timestamp, is_released): (u32, Address, u64, bool) = winner_data;
        Ok((round_num, winner, timestamp, is_released))
    }

    /// Get total arisan count
    pub fn get_arisan_count(env: Env) -> u32 {
        env.storage().instance().get(&CNT).unwrap_or(0)
    }
}

mod test;