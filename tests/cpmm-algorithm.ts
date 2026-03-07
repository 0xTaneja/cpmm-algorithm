import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { PredMarket } from "../target/types/pred_market";
import { PublicKey, SystemProgram } from "@solana/web3.js";
import {  TOKEN_PROGRAM_ID } from "@solana/spl-token";
import { createMint,createAccount,mintTo,getOrCreateAssociatedTokenAccount } from "@solana/spl-token";
import { BN } from "bn.js";



describe("pred-market", () => {

  const slug = "btc-100k";
  const description = "Will BTC hit 100k";
  const resolutionTime = new anchor.BN(Math.floor(Date.now()/1000)+10);
  
  // Configure the client to use the local cluster.
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.predMarket as Program<PredMarket>;

  let [marketPda,marketBump] = PublicKey.findProgramAddressSync([Buffer.from("market"),provider.wallet.publicKey.toBuffer(),Buffer.from(slug)],program.programId);

  let [yesmintPda] = PublicKey.findProgramAddressSync([Buffer.from("yes_mint"),marketPda.toBuffer()],program.programId);
  
  let [nomintPda] = PublicKey.findProgramAddressSync([Buffer.from("no_mint"),marketPda.toBuffer()],program.programId);
   
  let signer = provider.wallet.publicKey;

  let [poolYes,poolYesBump] = PublicKey.findProgramAddressSync([Buffer.from("pool_yes"),marketPda.toBuffer()],program.programId);
  let [poolNo,poolNoBump] = PublicKey.findProgramAddressSync([Buffer.from("pool_no"),marketPda.toBuffer()],program.programId);

  
  let [usdc_vault,usdcBump] = PublicKey.findProgramAddressSync([Buffer.from("usdc_vault"),marketPda.toBuffer()],program.programId)
   
  let usdcMint: PublicKey;
  let userUsdcAccount:PublicKey;
  let userYesAccount:PublicKey;
  let userNoAccount:PublicKey;
  let userLqAccount: PublicKey;
  let [lqMint,lqMintBump] = PublicKey.findProgramAddressSync([Buffer.from("liquidity_mint"),marketPda.toBuffer()],program.programId);


  before(async()=>{
     usdcMint = await createMint(provider.connection,provider.wallet.payer,provider.wallet.publicKey,null,6,undefined,undefined,TOKEN_PROGRAM_ID);
     let ata  = await getOrCreateAssociatedTokenAccount(provider.connection,provider.wallet.payer,usdcMint,provider.wallet.publicKey,undefined,undefined,undefined,TOKEN_PROGRAM_ID);
     userUsdcAccount = ata.address;
     await mintTo(provider.connection,provider.wallet.payer,usdcMint,ata.address,provider.wallet.publicKey,1_000_000_000,undefined,undefined,TOKEN_PROGRAM_ID);


  })


  it("creates a market ", async () => {

    // Add your test here.
    const tx = await program.methods.createMarket(slug,description,resolutionTime).accountsPartial({
     signer:provider.wallet.publicKey,
     marketPda:marketPda,
     yesMintPda:yesmintPda,
     noMintPda:nomintPda,
     systemProgram: SystemProgram.programId,
     tokenProgram: TOKEN_PROGRAM_ID,
     lqMint:lqMint

    }).rpc();

    const market = await program.account.market.fetch(marketPda);
    console.log("Your transaction signature", tx);
    console.log("slug:",market.slug);
    console.log("description:",market.description);
    console.log("resolved:",market.resolved);
    console.log("creator:",market.creator.toBase58());
  });



  it("mints tokens",async() =>{
    userYesAccount = (await getOrCreateAssociatedTokenAccount(provider.connection,provider.wallet.payer,yesmintPda,provider.wallet.publicKey)).address;
    userNoAccount = (await getOrCreateAssociatedTokenAccount(provider.connection,provider.wallet.payer,nomintPda,provider.wallet.publicKey)).address;
    const tx = await program.methods.mintTokens(slug,new anchor.BN(100_000_000)).accountsPartial({
      signer:provider.wallet.publicKey,
      creator:provider.wallet.publicKey,
      marketPda:marketPda,
      yesMintPda:yesmintPda,
      noMintPda:nomintPda,
      userUsdc:userUsdcAccount,
      usdcVault:usdc_vault,
      userYesAccount:userYesAccount,
      userNoAccount:userNoAccount,
      usdcMint:usdcMint,
      tokenProgram:TOKEN_PROGRAM_ID
    }).rpc();

     console.log("Your transaction signature", tx);
const yesBalance = await provider.connection.getTokenAccountBalance(userYesAccount);
const noBalance = await provider.connection.getTokenAccountBalance(userNoAccount);
console.log("YES tokens:", yesBalance.value.uiAmount);
console.log("NO tokens:", noBalance.value.uiAmount);
  })


  it("adds liquidity",async()=>{
      const user_lq = await getOrCreateAssociatedTokenAccount(provider.connection,provider.wallet.payer,lqMint,provider.wallet.publicKey);
    userLqAccount = user_lq.address;
    const tx = await program.methods.addLiquidity(slug,new anchor.BN(50_000_000),new anchor.BN(50_000_000)).accountsPartial({
      creator:provider.wallet.publicKey,
      userYesAccount:userYesAccount,
      userNoAccount:userNoAccount,
      lqMint:lqMint,
      userLpAccount:user_lq.address
    }).rpc();
    
    console.log("Your transaction signature",tx);
    const poolYesBalance = await provider.connection.getTokenAccountBalance(poolYes);
    const poolNoBalance = await provider.connection.getTokenAccountBalance(poolNo);
  

    console.log ("Pool Yes Tokens : ",poolYesBalance);
    console.log("Pool No Token",poolNoBalance);
    const lpBalance = await provider.connection.getTokenAccountBalance(user_lq.address);
    console.log("LP Tokens:", lpBalance.value.uiAmount);

  })
  
   it("remove liquidity",async()=>{
    const tx = await program.methods.removeLiquidity(slug,new anchor.BN(25_000_000)).accountsPartial({
      creator:provider.wallet.publicKey,
      signer:provider.wallet.publicKey,
      marketPda:marketPda,
      userYesAccount:userYesAccount,
      userNoAccount:userNoAccount,
      lqMint:lqMint,
      userLpAccount:userLqAccount,
      poolYesToken:poolYes,
      poolNoToken:poolNo,
      tokenProgram:TOKEN_PROGRAM_ID
    }).rpc();

    console.log("Transaction Suceeded",tx);

    const yes_token_balance = await provider.connection.getTokenAccountBalance(userYesAccount);
    const no_token_balance = await provider.connection.getTokenAccountBalance(userNoAccount);
    const lp = await provider.connection.getTokenAccountBalance(userLqAccount);
    const pool_yes_balance = await provider.connection.getTokenAccountBalance(poolYes); 
    const pool_no_balance = await provider.connection.getTokenAccountBalance(poolNo);

    console.log("Yes Token ",yes_token_balance);
    console.log("No Token : ",no_token_balance);
    console.log("Lp Balance: ",lp);
    console.log("Pool Yes Balance: ",pool_yes_balance);
    console.log("Pool No Balance",pool_no_balance);

   })

  it("swap tokens",async()=>{
    const tx = await program.methods.swapAccount(slug,new anchor.BN(10_000_000),true,new anchor.BN(0)).accountsPartial({
      creator:provider.wallet.publicKey,
      signer:provider.wallet.publicKey,
      marketPda:marketPda,
      userYesAccount:userYesAccount,
      userNoAccount:userNoAccount,
      poolYesToken:poolYes,
      poolNoToken:poolNo,
      tokenProgram:TOKEN_PROGRAM_ID,
  
    }).rpc();

    console.log("Transaction : ",tx);
    const yesBalance = await provider.connection.getTokenAccountBalance(userYesAccount);
    const noBalance = await provider.connection.getTokenAccountBalance(userNoAccount);

    console.log("Yes Balance : ",yesBalance);
    console.log("No Balance : ",noBalance);
  })


  
  it("resolves market",async() => {
    await new Promise(resolve => setTimeout(resolve, 11000));
    const tx = await program.methods.resolve(slug,1).accountsPartial({
      creator:provider.wallet.publicKey,
      signer:provider.wallet.publicKey,
      marketPda:marketPda
    }).rpc();

    console.log("Transaction Successful",tx);

    const market = await program.account.market.fetch(marketPda);
    console.log("Resolved",market.resolved);
    console.log("Winning Outcome", market.winningOutcome);
  })

  it("redeem tokens",async() =>{
    const tx = await program.methods.redeem(slug,new anchor.BN(40_000_000)).accountsPartial({
      creator:provider.wallet.publicKey,
      signer:provider.wallet.publicKey,
      marketPda:marketPda,
      tokenProgram:TOKEN_PROGRAM_ID,
      yesMintPda:yesmintPda,
      noMintPda:nomintPda,
      userUsdc:userUsdcAccount,
      usdcVault:usdc_vault,
      userWinningAccount: userYesAccount,

    }).rpc();


    console.log("Transaction Successful",tx);
    const usdcBalance = await provider.connection.getTokenAccountBalance(userUsdcAccount);
    const yesBalance = await provider.connection.getTokenAccountBalance(userYesAccount);

    console.log("USDC Balance : ",usdcBalance);
    console.log("Yes Balance  :",yesBalance);
  })
});
