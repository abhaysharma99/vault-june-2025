import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { CollateralVault } from "../target/types/collateral_vault";
import { 
  Keypair, 
  PublicKey, 
  SystemProgram, 
  LAMPORTS_PER_SOL 
} from "@solana/web3.js";
import {
  createMint,
  getOrCreateAssociatedTokenAccount,
  mintTo,
  TOKEN_PROGRAM_ID,
} from "@solana/spl-token";
import { assert } from "chai";
import BN from "bn.js";

describe("multisig_vault", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.CollateralVault as Program<CollateralVault>;
  
  // Test accounts
  let admin: Keypair;
  let signer1: Keypair;
  let signer2: Keypair;
  let signer3: Keypair;
  let recipient: Keypair;
  let usdtMint: PublicKey;
  
  // PDAs
  let vault: PublicKey;
  let multisigVault: PublicKey;
  
  // Constants
  const VAULT_SEED = Buffer.from("vault");
  const MULTISIG_SEED = Buffer.from("multisig");
  const DECIMALS = 6;
  const DEPOSIT_AMOUNT = new BN(100000 * 10 ** DECIMALS);
  
  before(async () => {
    // Create test accounts
    admin = Keypair.generate();
    signer1 = Keypair.generate();
    signer2 = Keypair.generate();
    signer3 = Keypair.generate();
    recipient = Keypair.generate();
    
    // Airdrop SOL
    const airdropPromises = [admin, signer1, signer2, signer3, recipient].map(async (account) => {
      const signature = await provider.connection.requestAirdrop(
        account.publicKey,
        2 * LAMPORTS_PER_SOL
      );
      await provider.connection.confirmTransaction(signature);
    });
    await Promise.all(airdropPromises);
    
    // Create USDT mint
    usdtMint = await createMint(
      provider.connection,
      admin,
      admin.publicKey,
      null,
      DECIMALS
    );
    
    // Derive PDAs
    [vault] = await PublicKey.findProgramAddress(
      [VAULT_SEED, signer1.publicKey.toBuffer()],
      program.programId
    );
    
    [multisigVault] = await PublicKey.findProgramAddress(
      [MULTISIG_SEED, vault.toBuffer()],
      program.programId
    );
    
    // Initialize vault
    const vaultTokenAccount = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      signer1,
      usdtMint,
      vault,
      true
    );
    
    await program.methods
      .initializeVault()
      .accounts({
        user: signer1.publicKey,
        vault: vault,
        usdtMint: usdtMint,
        vaultTokenAccount: vaultTokenAccount.address,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .signers([signer1])
      .rpc();
    
    // Mint and deposit some USDT
    const signer1TokenAccount = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      admin,
      usdtMint,
      signer1.publicKey
    );
    
    await mintTo(
      provider.connection,
      admin,
      usdtMint,
      signer1TokenAccount.address,
      admin,
      1000000 * 10 ** DECIMALS
    );
    
    await program.methods
      .deposit(DEPOSIT_AMOUNT)
      .accounts({
        user: signer1.publicKey,
        vault: vault,
        userTokenAccount: signer1TokenAccount.address,
        vaultTokenAccount: vaultTokenAccount.address,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .signers([signer1])
      .rpc();
  });
  
  describe("Initialize Multisig Vault", () => {
    it("Should initialize a multisig vault with 2-of-3 threshold", async () => {
      const signers = [
        signer1.publicKey,
        signer2.publicKey,
        signer3.publicKey
      ];
      const threshold = 2;
      
      await program.methods
        .initializeMultisigVault(signers, threshold)
        .accounts({
          initializer: signer1.publicKey,
          vault: vault,
          multisigVault: multisigVault,
          systemProgram: SystemProgram.programId,
        })
        .signers([signer1])
        .rpc();
      
      const multisigAccount = await program.account.multisigVault.fetch(multisigVault);
      assert.equal(multisigAccount.vault.toString(), vault.toString());
      assert.equal(multisigAccount.signers.length, 3);
      assert.equal(multisigAccount.threshold, 2);
      assert.equal(multisigAccount.pendingTransaction, null);
    });
    
    it("Should fail with invalid threshold", async () => {
      const newSigner = Keypair.generate();
      await provider.connection.requestAirdrop(
        newSigner.publicKey,
        LAMPORTS_PER_SOL
      );
      
      const [newVault] = await PublicKey.findProgramAddress(
        [VAULT_SEED, newSigner.publicKey.toBuffer()],
        program.programId
      );
      
      const [newMultisig] = await PublicKey.findProgramAddress(
        [MULTISIG_SEED, newVault.toBuffer()],
        program.programId
      );
      
      const signers = [newSigner.publicKey, signer2.publicKey];
      
      try {
        await program.methods
          .initializeMultisigVault(signers, 3) // threshold > signers
          .accounts({
            initializer: newSigner.publicKey,
            vault: newVault,
            multisigVault: newMultisig,
            systemProgram: SystemProgram.programId,
          })
          .signers([newSigner])
          .rpc();
        assert.fail("Should have failed");
      } catch (error) {
        assert.ok(error.toString().includes("InvalidThreshold"));
      }
    });
  });
  
  describe("Propose and Approve Withdrawal", () => {
    it("Should propose a withdrawal", async () => {
      const amount = new BN(10000 * 10 ** DECIMALS);
      
      await program.methods
        .proposeWithdrawal(amount, recipient.publicKey)
        .accounts({
          proposer: signer1.publicKey,
          multisigVault: multisigVault,
        })
        .signers([signer1])
        .rpc();
      
      const multisigAccount = await program.account.multisigVault.fetch(multisigVault);
      assert.ok(multisigAccount.pendingTransaction !== null);
      assert.equal(multisigAccount.pendingTransaction.amount.toString(), amount.toString());
      assert.equal(
        multisigAccount.pendingTransaction.recipient.toString(), 
        recipient.publicKey.toString()
      );
      assert.equal(multisigAccount.pendingTransaction.signatures.length, 1);
    });
    
    it("Should allow signer2 to approve", async () => {
      await program.methods
        .approveTransaction()
        .accounts({
          signer: signer2.publicKey,
          multisigVault: multisigVault,
        })
        .signers([signer2])
        .rpc();
      
      const multisigAccount = await program.account.multisigVault.fetch(multisigVault);
      assert.equal(multisigAccount.pendingTransaction.signatures.length, 2);
    });
    
    it("Should fail if signer tries to approve twice", async () => {
      try {
        await program.methods
          .approveTransaction()
          .accounts({
            signer: signer2.publicKey,
            multisigVault: multisigVault,
          })
          .signers([signer2])
          .rpc();
        assert.fail("Should have failed");
      } catch (error) {
        assert.ok(error.toString().includes("AlreadySigned"));
      }
    });
    
    it("Should execute withdrawal with sufficient signatures", async () => {
      await program.methods
        .executeMultisigWithdrawal()
        .accounts({
          executor: signer1.publicKey,
          multisigVault: multisigVault,
          vault: vault,
        })
        .signers([signer1])
        .rpc();
      
      const multisigAccount = await program.account.multisigVault.fetch(multisigVault);
      assert.equal(multisigAccount.pendingTransaction, null);
    });
  });
  
  describe("Security Tests", () => {
    it("Should prevent non-signer from proposing", async () => {
      const nonSigner = Keypair.generate();
      await provider.connection.requestAirdrop(
        nonSigner.publicKey,
        LAMPORTS_PER_SOL
      );
      
      try {
        await program.methods
          .proposeWithdrawal(new BN(1000), recipient.publicKey)
          .accounts({
            proposer: nonSigner.publicKey,
            multisigVault: multisigVault,
          })
          .signers([nonSigner])
          .rpc();
        assert.fail("Should have failed");
      } catch (error) {
        assert.ok(error.toString().includes("NotASigner"));
      }
    });
    
    it("Should prevent non-signer from approving", async () => {
      // First propose a new transaction
      await program.methods
        .proposeWithdrawal(new BN(5000 * 10 ** DECIMALS), recipient.publicKey)
        .accounts({
          proposer: signer1.publicKey,
          multisigVault: multisigVault,
        })
        .signers([signer1])
        .rpc();
      
      const nonSigner = Keypair.generate();
      await provider.connection.requestAirdrop(
        nonSigner.publicKey,
        LAMPORTS_PER_SOL
      );
      
      try {
        await program.methods
          .approveTransaction()
          .accounts({
            signer: nonSigner.publicKey,
            multisigVault: multisigVault,
          })
          .signers([nonSigner])
          .rpc();
        assert.fail("Should have failed");
      } catch (error) {
        assert.ok(error.toString().includes("NotASigner"));
      }
    });
  });
});

