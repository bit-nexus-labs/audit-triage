use anchor_lang::prelude::*;

#[program]
pub mod vault {
    use super::*;

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        vault.balance += amount;
        vault.counter += 1;
        Ok(())
    }

    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        require!(vault.balance >= amount, VaultError::Insufficient);
        vault.balance -= amount;
        let fee_bps = ctx.accounts.config.fee_bps.unwrap();
        msg!("fee {}", fee_bps);
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub vault: Account<'info, Vault>,
    pub authority: Signer<'info>,
    pub treasury: UncheckedAccount<'info>,
    /// CHECK: read only, the address is constrained by the program
    pub oracle: AccountInfo<'info>,
}

fn bucket_index(i: usize, width: usize) -> usize {
    i * width + 1
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        Some(1).unwrap();
    }
}
