use anchor_lang::prelude::*;
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token,TokenAccount};
use std::cmp::min;
use num_integer::sqrt;

declare_id!("AWvjZBz9RT1UGz88TPjCNGzu7U4c19jfaT52Sr8BkFVb");

#[account]
pub struct Market {
  pub slug: String,
  pub bump:u8,
  pub description: String,
  pub creator: Pubkey,
  pub resolution_time: i64,
  pub resolved: bool,
  pub winning_outcome:u8,
  pub yes_mint_address: Pubkey,
  pub no_mint_address: Pubkey,
  pub created_at:i64
}

#[program]
pub mod pred_market {
    
    use super::*;

    pub fn create_market(ctx: Context<CreateMarket>, slug:String, description: String, resolution_time:i64) -> Result<()> {
        let market = &mut ctx.accounts.market_pda;
        market.slug = slug;
        market.description = description;
        market.resolution_time = resolution_time;
        market.creator = ctx.accounts.signer.key();
        market.bump = ctx.bumps.market_pda;
        market.winning_outcome = 0;
        market.resolved = false;
        market.yes_mint_address = ctx.accounts.yes_mint_pda.key();
        market.no_mint_address = ctx.accounts.no_mint_pda.key();
        market.created_at = Clock::get()?.unix_timestamp;
        Ok(())
    }

 
 pub fn mint_tokens(ctx:Context<MintTokens>,slug:String,amount:u64)->Result<()>{
        require!(amount > 0 , ErrorCode::ZeroAmount);
        require!(!ctx.accounts.market_pda.resolved,ErrorCode::MarketResolved);  
        let creator_key = ctx.accounts.creator.key();
        let slug_bytes = slug.as_bytes();
        let bump = ctx.bumps.market_pda;
        let cpi_context = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            token::Transfer {
                from: ctx.accounts.user_usdc.to_account_info(),
                to: ctx.accounts.usdc_vault.to_account_info(),
                authority:ctx.accounts.signer.to_account_info(),
            }
        );
       token::transfer(cpi_context, amount)?;
        let seeds = [b"market" as &[u8],creator_key.as_ref(),slug_bytes,&[bump]];
        let signer_seeds = &[&seeds[..]];


        let yes_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(), token::MintTo{
                mint:ctx.accounts.yes_mint_pda.to_account_info(),
                to:ctx.accounts.user_yes_account.to_account_info(),
                authority:ctx.accounts.market_pda.to_account_info()
            }, signer_seeds);
        token::mint_to(yes_ctx,amount)?;
        
        let no_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),token::MintTo{
                mint:ctx.accounts.no_mint_pda.to_account_info(),
                to:ctx.accounts.user_no_account.to_account_info(),
                authority:ctx.accounts.market_pda.to_account_info()
            },signer_seeds);
        token::mint_to(no_ctx,amount)?;
        Ok(())
    }

    pub fn add_liquidity(ctx:Context<AddLiquidity>,slug:String,yes_amount:u64,no_amount:u64) -> Result<()> {
       require!(yes_amount > 0 && no_amount > 0, ErrorCode::ZeroAmount);
       require!(!ctx.accounts.market_pda.resolved,ErrorCode::MarketResolved);
       let pool_yes_balance  = ctx.accounts.pool_yes_token.amount;
       let pool_no_balance = ctx.accounts.pool_no_token.amount;
       let supply = ctx.accounts.lq_mint.supply;

       let cpi_context_y = CpiContext::new(
        ctx.accounts.token_program.to_account_info(), token::Transfer{
            from:ctx.accounts.user_yes_account.to_account_info(),
            to: ctx.accounts.pool_yes_token.to_account_info(),
            authority: ctx.accounts.signer.to_account_info(),
        });
        token::transfer(cpi_context_y,yes_amount)?;

        let cpi_context_n = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            token::Transfer{
                from: ctx.accounts.user_no_account.to_account_info(),
                to: ctx.accounts.pool_no_token.to_account_info(),
                authority:ctx.accounts.signer.to_account_info(),
            }
        );
        token::transfer(cpi_context_n,no_amount)?;
        let lp_tokens;
        if supply == 0 {
          let product = yes_amount.checked_mul(no_amount).ok_or(ErrorCode::MathOverflow)?;
          lp_tokens = sqrt(product);
        } 
        else {
            lp_tokens = min(yes_amount.checked_mul(supply).ok_or(ErrorCode::MathOverflow)?.checked_div(pool_yes_balance).ok_or(ErrorCode::MathOverflow)?,no_amount.checked_mul(supply).ok_or(ErrorCode::MathOverflow)?.checked_div(pool_no_balance).ok_or(ErrorCode::MathOverflow)?);

        }
        let creator_key = ctx.accounts.market_pda.creator.key();
        let slug_bytes = slug.as_bytes();
        let bump = ctx.bumps.market_pda;
        let seeds = [b"market" as &[u8],creator_key.as_ref(),slug_bytes,&[bump]];
        let signer_seeds = &[&seeds[..]];

        let cpi_lp = CpiContext::new_with_signer(
           ctx.accounts.token_program.to_account_info() , 
           token::MintTo{
            mint:ctx.accounts.lq_mint.to_account_info(),
            to:ctx.accounts.user_lp_account.to_account_info(),
            authority:ctx.accounts.market_pda.to_account_info(),
           }, signer_seeds);
        token::mint_to(cpi_lp, lp_tokens)?;
        Ok(())
    }

    pub fn swap_account(ctx:Context<SwapAccount>,slug:String,amount_in:u64,direction:bool,min_amount_out:u64) -> Result<()>{
        require!(amount_in > 0, ErrorCode::ZeroAmount);
        require!(!ctx.accounts.market_pda.resolved,ErrorCode::MarketResolved);
        let pool_yes = ctx.accounts.pool_yes_token.amount;
        let pool_no= ctx.accounts.pool_no_token.amount;
        require!(pool_yes > 0 && pool_no > 0, ErrorCode::EmptyPool);
        let k = pool_yes.checked_mul(pool_no).ok_or(ErrorCode::MathOverflow)?;
        let amount_out;
        let (from_pool,to_pool,from_user,to_user);
        if direction == true {
            let fee = amount_in.checked_mul(2).ok_or(ErrorCode::MathOverflow)?.checked_div(100).ok_or(ErrorCode::MathOverflow)?;
            let amount_in_after_fee = amount_in.checked_sub(fee).ok_or(ErrorCode::MathOverflow)?;

            let new_pool_yes = pool_yes.checked_add(amount_in_after_fee).ok_or(ErrorCode::MathOverflow)?;
            let new_pool_no = k.checked_div(new_pool_yes).ok_or(ErrorCode::MathOverflow)?;
            amount_out = pool_no.checked_sub(new_pool_no).ok_or(ErrorCode::MathOverflow)?;
            from_user = ctx.accounts.user_yes_account.to_account_info();
            to_pool = ctx.accounts.pool_yes_token.to_account_info();
            to_user = ctx.accounts.user_no_account.to_account_info();
            from_pool = ctx.accounts.pool_no_token.to_account_info();
        } 
        else {
            let fee = amount_in.checked_mul(2).ok_or(ErrorCode::MathOverflow)?.checked_div(100).ok_or(ErrorCode::MathOverflow)?;
            let amount_in_after_fee = amount_in.checked_sub(fee).ok_or(ErrorCode::MathOverflow)?;

            let new_pool_no = pool_no.checked_add(amount_in_after_fee).ok_or(ErrorCode::MathOverflow)?;
            let new_pool_yes = k.checked_div(new_pool_no).ok_or(ErrorCode::MathOverflow)?;
            amount_out = pool_yes.checked_sub(new_pool_yes).ok_or(ErrorCode::MathOverflow)?;
            from_user = ctx.accounts.user_no_account.to_account_info();
            to_pool = ctx.accounts.pool_no_token.to_account_info();
            to_user = ctx.accounts.user_yes_account.to_account_info();
            from_pool = ctx.accounts.pool_yes_token.to_account_info();
            
        }
        require!(amount_out >= min_amount_out,ErrorCode::SlippageExceeded);
        let in_context = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            token::Transfer{
                from:from_user,
                to: to_pool,
                authority: ctx.accounts.signer.to_account_info(),
            }
        );

        token::transfer(in_context,amount_in)?;

        let creator_key = ctx.accounts.creator.key();
        let slug_bytes = slug.as_bytes();
        let bump = ctx.bumps.market_pda;
        let seeds = &[b"market" as &[u8], creator_key.as_ref(), slug_bytes, &[bump]];
        let signer_seeds = &[&seeds[..]];

        let out_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            token::Transfer {
                from: from_pool,
                to: to_user,
                authority: ctx.accounts.market_pda.to_account_info(),
            },
        signer_seeds,
);
token::transfer(out_ctx, amount_out)?;
        Ok(())
    }


    pub fn resolve(ctx:Context<Resolve>,slug: String,winning_outcome: u8) -> Result<()> {
        let clock = Clock::get()?;
        require!(clock.unix_timestamp >= ctx.accounts.market_pda.resolution_time, ErrorCode::TooEarlyToResolve);

        require!(!ctx.accounts.market_pda.resolved, ErrorCode::MarketResolved);
        require!(ctx.accounts.signer.key() == ctx.accounts.market_pda.creator,ErrorCode::Unauthorized);
        require!(winning_outcome==1||winning_outcome==2,ErrorCode::InvalidOutcome);
        ctx.accounts.market_pda.resolved = true;
        ctx.accounts.market_pda.winning_outcome = winning_outcome;
        Ok(())
    }

    pub fn redeem(ctx:Context<Redeem>,slug: String,amount:u64) -> Result<()> {
        require!(amount>0,ErrorCode::ZeroAmount);
        require!(ctx.accounts.market_pda.resolved,ErrorCode::MarketNotResolved);
        let market = &ctx.accounts.market_pda;
        if market.winning_outcome == 1{
           require!(ctx.accounts.user_winning_account.mint == market.yes_mint_address,ErrorCode::WrongMint);

        }
        else {
           require!(ctx.accounts.user_winning_account.mint == market.no_mint_address,ErrorCode::WrongMint);
        }
        
        let winning_mint = if market.winning_outcome == 1{
            ctx.accounts.yes_mint_pda.to_account_info()
        }
        else {
            ctx.accounts.no_mint_pda.to_account_info()
        };

        let token_cpi = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            token::Burn{
                mint:winning_mint,
                from:ctx.accounts.user_winning_account.to_account_info(),
                authority:ctx.accounts.signer.to_account_info(),
            }
        );
        token::burn(token_cpi, amount)?;

        let creator_key = ctx.accounts.creator.key();
        let slug_bytes = slug.as_bytes();
        let bump = ctx.bumps.market_pda;
        let seeds = &[b"market" as &[u8], creator_key.as_ref(), slug_bytes, &[bump]];
        let signer_seeds = &[&seeds[..]];
        
        let transfer_cpi = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info()
            , token::Transfer{
                from:ctx.accounts.usdc_vault.to_account_info(),
                to: ctx.accounts.user_usdc.to_account_info(),
                authority: ctx.accounts.market_pda.to_account_info(),
            }, signer_seeds);

        token::transfer(transfer_cpi, amount)?;

        
        Ok(())
    }

    pub fn remove_liquidity(ctx:Context<RemoveLiquidity>,slug: String,lp_amount:u64) -> Result<()>{
        require!(lp_amount>0,ErrorCode::ZeroAmount);
        
        let pool_yes_token_amount = ctx.accounts.pool_yes_token.amount;
        let pool_no_token_amount = ctx.accounts.pool_no_token.amount;
        let total_supply = ctx.accounts.lq_mint.supply;

        let yes_out = lp_amount.checked_mul(pool_yes_token_amount).ok_or(ErrorCode::MathOverflow)?.checked_div(total_supply).ok_or(ErrorCode::MathOverflow)?;
        let no_out = lp_amount.checked_mul(pool_no_token_amount).ok_or(ErrorCode::MathOverflow)?.checked_div(total_supply).ok_or(ErrorCode::MathOverflow)?;

        let cpi_b = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
             token::Burn{
                mint:ctx.accounts.lq_mint.to_account_info(),
                from:ctx.accounts.user_lp_account.to_account_info(),
                authority:ctx.accounts.signer.to_account_info()
             });
        token::burn(cpi_b, lp_amount)?;
        
        let bump = ctx.bumps.market_pda;
        let creator_key = ctx.accounts.creator.key();
        let slug_bytes = slug.as_bytes();
        let seeds = [b"market" as &[u8],creator_key.as_ref(),slug_bytes,&[bump]];
        let signer_seeds = &[&seeds[..]];

        let cpi_y = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info()
            , token::Transfer{
                from:ctx.accounts.pool_yes_token.to_account_info(),
                to:ctx.accounts.user_yes_account.to_account_info(),
                authority:ctx.accounts.market_pda.to_account_info()
            }, signer_seeds);
        token::transfer(cpi_y, yes_out)?;
         
       let cpi_n = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info()
            , token::Transfer{
                from:ctx.accounts.pool_no_token.to_account_info(),
                to:ctx.accounts.user_no_account.to_account_info(),
                authority:ctx.accounts.market_pda.to_account_info()
            }, signer_seeds);
        token::transfer(cpi_n, no_out)?;
        Ok(())
    }
}


#[error_code]
pub enum ErrorCode {
    #[msg("Market has already been resolved")]
    MarketResolved,
    #[msg("Market has not been resolved")]
    MarketNotResolved,
    #[msg("Only the Market Creator can resolve")]
    Unauthorized,
    #[msg("Winning Outcome can only be 1 (YES) or 2 (NO)")]
    InvalidOutcome,
    #[msg("Wrong Mint for redemption")]
    WrongMint,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Math Overflow")]
    MathOverflow,
    #[msg("Pool has no liquyidity")]
    EmptyPool,
    #[msg("Cannot resolve before resolution time")]
    TooEarlyToResolve,
    #[msg("Slippage tolerance Exceeded")]
    SlippageExceeded,
}


#[derive(Accounts)]
#[instruction(slug: String)]
pub struct CreateMarket<'info>{
    #[account(mut)]
    pub signer: Signer<'info>,
    #[account(
        init,
        payer = signer,
        space = 8 + 54 + 1 + 204 + 32+ 8 + 1 + 1 + 32 + 32 + 8,
        seeds = [b"market",signer.key().as_ref(),slug.as_bytes()],
        bump,
    )] 
    pub market_pda: Account<'info, Market>,
    #[account(
        init,
        payer = signer,
        mint::decimals = 6,
        mint::authority = market_pda,
        seeds = [b"yes_mint",market_pda.key().as_ref()],
        bump
    )]
    pub yes_mint_pda: Account<'info,Mint>,
    #[account(
        init,
        payer = signer,
        mint::decimals = 6,
        mint::authority = market_pda,
        seeds = [b"no_mint",market_pda.key().as_ref()],
        bump
    )]

    
    pub no_mint_pda: Account<'info,Mint>,

    #[account(
        init,
        payer = signer,
        mint::decimals = 6,
        mint::authority = market_pda,
        seeds = [b"liquidity_mint",market_pda.key().as_ref()],
        bump
        
    )]
    pub lq_mint : Account<'info,Mint>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info,Token>,

}

#[derive(Accounts)]
#[instruction(slug:String)]
pub struct MintTokens<'info>{
 #[account(mut)]
 pub signer: Signer<'info>,
 /// CHECK: only used for PDA seed derivation
 pub creator: AccountInfo<'info>,
 #[account(
    mut,
    seeds = [b"market",creator.key().as_ref(),slug.as_bytes()],
    bump
 )]
 pub market_pda: Account<'info,Market>,
  #[account(
        mut,
        seeds = [b"yes_mint",market_pda.key().as_ref()],
        bump
    )]
    pub yes_mint_pda: Account<'info,Mint>,
    #[account(
        mut,
        seeds = [b"no_mint",market_pda.key().as_ref()],
        bump
    )]
    pub no_mint_pda: Account<'info,Mint>,
    #[account(
    mut
        
    )]
    pub user_usdc: Account<'info,TokenAccount>,

    #[account(
        init_if_needed,
        payer = signer,
        token::mint = usdc_mint,
        token::authority = market_pda,
        seeds=[b"usdc_vault",market_pda.key().as_ref()],
        bump
    )]
    pub usdc_vault : Account<'info,TokenAccount>,
    
    #[account(
      mut
    )]
    pub user_yes_account : Account<'info,TokenAccount>,

    #[account(
     mut
    )]
    pub user_no_account: Account<'info,TokenAccount>,

    #[account(
       
    )]
    pub usdc_mint: Account<'info,Mint>,
    pub system_program: Program<'info,System>,
    pub token_program: Program<'info,Token>

}
#[derive(Accounts)]
#[instruction(slug:String)]
pub struct AddLiquidity<'info>{
    #[account(
        mut
    )]
    pub signer: Signer<'info>,
     /// CHECK: only used for PDA seed derivation
    pub creator: AccountInfo<'info>,
    #[account(
        mut,
        seeds = [b"market",creator.key().as_ref(),slug.as_bytes()],
        bump
    )]
    pub market_pda: Account<'info,Market>,
    #[account(
        init_if_needed,
        payer = signer,
        token::mint = yes_mint_pda,
        token::authority = market_pda,
        seeds = [b"pool_yes",market_pda.key().as_ref()],
        bump
    )]
    pub pool_yes_token: Account<'info,TokenAccount>,
      #[account(
        init_if_needed,
        payer = signer,
        token::mint = no_mint_pda,
        token::authority = market_pda,
        seeds = [b"pool_no",market_pda.key().as_ref()],
        bump
    )]
    pub pool_no_token: Account<'info,TokenAccount>,


    #[account(
        mut,
        seeds = [b"yes_mint",market_pda.key().as_ref()],
        bump
    )]
    pub yes_mint_pda: Account<'info,Mint>,
    #[account(
        mut,
        seeds = [b"no_mint",market_pda.key().as_ref()],
        bump
    )]
    pub no_mint_pda: Account<'info,Mint>,

    #[account(
        mut
    )]
    pub user_yes_account : Account<'info,TokenAccount>,
    #[account(
        mut
    )]
    pub user_no_account: Account<'info,TokenAccount>,
    #[account(
        mut
    )]

    pub user_lp_account: Account<'info,TokenAccount>,

    #[account(
        mut,
        seeds = [b"liquidity_mint",market_pda.key().as_ref()],
        bump
    )]
    pub lq_mint: Account<'info,Mint>,
    pub token_program: Program<'info,Token>,
    pub system_program: Program<'info,System>
  
}

#[derive(Accounts)]
#[instruction(slug:String)]
pub struct SwapAccount<'info>{
    #[account(
     mut
    )]
    pub signer: Signer<'info>,
     
    /// CHECK: only used for PDA seed derivation
    pub creator: AccountInfo<'info>,
    
    #[account(
        mut,
        seeds = [b"market",creator.key().as_ref(),slug.as_bytes()],
        bump
    )]
    pub market_pda: Account<'info,Market>,

    #[account(
        mut,
        seeds = [b"pool_yes",market_pda.key().as_ref()],
        bump
    )]
    pub pool_yes_token: Account<'info,TokenAccount>,
    
    #[account(
        mut,
        seeds = [b"pool_no",market_pda.key().as_ref()],
        bump
    )]
    pub pool_no_token: Account<'info,TokenAccount>,

    #[account(mut)]
    pub user_yes_account: Account<'info,TokenAccount>,

    #[account(mut)]
    pub user_no_account: Account<'info,TokenAccount>,


    pub token_program: Program<'info,Token>

}

#[derive(Accounts)]
#[instruction(slug:String)]
pub struct Resolve<'info>{

    #[account(mut)]
    pub signer: Signer<'info>,

    ///CHECK: only used for PDA Seed Derivation
    pub creator: AccountInfo<'info>,

    #[account(
        mut,
        seeds = [b"market",creator.key().as_ref(),slug.as_bytes()],
        bump
    )]
    pub market_pda: Account<'info,Market>,

}

#[derive(Accounts)]
#[instruction(slug: String)]
pub struct Redeem<'info>{
    #[account(mut)]
    pub signer: Signer<'info>,
    ///CHECK: only used for pda seed derivation
    pub creator: AccountInfo<'info>,
    #[account(
        mut,
        seeds = [b"market",creator.key().as_ref(),slug.as_bytes()],
        bump
    )]
    pub market_pda: Account<'info,Market>,
    #[account(
        mut,
        seeds = [b"yes_mint",market_pda.key().as_ref()],
        bump
    )]
    pub yes_mint_pda: Account<'info,Mint>,
    #[account(
        mut,
        seeds = [b"no_mint",market_pda.key().as_ref()],
        bump
    )]
    pub no_mint_pda: Account<'info,Mint>,
    #[account(mut)]
    pub user_winning_account: Account<'info,TokenAccount>,

    #[account(
       
        mut,
        seeds=[b"usdc_vault",market_pda.key().as_ref()],
        bump
    )]
    pub usdc_vault : Account<'info,TokenAccount>,
    #[account(
    mut
    )]
    pub user_usdc: Account<'info,TokenAccount>,
    pub token_program: Program<'info,Token>



}

#[derive(Accounts)]
#[instruction(slug: String)]

pub struct RemoveLiquidity<'info> {
    #[account(mut)]
    pub signer: Signer<'info>,
    ///CHECK : only used for PDA Seed Derivation
    pub creator: AccountInfo<'info>,

 
    #[account(
        mut,
        seeds = [b"market",creator.key().as_ref(),slug.as_bytes()],
        bump
    )]
    pub market_pda: Account<'info,Market>,

    #[account(
        mut,
        seeds = [b"pool_yes",market_pda.key().as_ref()],
        bump
    )]
    pub pool_yes_token: Account<'info,TokenAccount>,
    
    #[account(
        mut,
        seeds = [b"pool_no",market_pda.key().as_ref()],
        bump
    )]
    pub pool_no_token: Account<'info,TokenAccount>,
    
    #[account(mut)]
    pub user_yes_account: Account<'info,TokenAccount>,

    #[account(mut)]
    pub user_no_account: Account<'info,TokenAccount>,

    #[account(
        mut,
        seeds = [b"liquidity_mint",market_pda.key().as_ref()],
        bump
    )]
    pub lq_mint: Account<'info,Mint>,

    #[account(
        mut
    )]
    pub user_lp_account: Account<'info,TokenAccount>,
    pub token_program: Program<'info,Token>,
    
}