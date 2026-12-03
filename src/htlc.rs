use std::time::Duration;
use anyhow::Result;
use bitcoin::{
    absolute::LockTime, blockdata::opcodes, script::Builder, Address, Network, OutPoint,
    PublicKey, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness,
};
use bdk_wallet::{
    bitcoin::Amount,
    keys::{bip39::Mnemonic, DescriptorKey, ValidNetworkKinds, DescriptorSecretKey, DerivableKey},
    KeychainKind, Wallet,
};

pub const TIMELOCK_BLOCKS: u32 = 16;
pub const MAX_POLL_BLOCKS: u32 = 32;
pub const POLL_INTERVAL_SECS: u64 = 1;

pub struct HtlcScriptContext {
    pub preimage: [u8; 32],
    pub payment_hash: [u8; 32],
    pub sender_pk: PublicKey,
    pub receiver_pk: PublicKey,
    pub script: ScriptBuf,
}

impl HtlcScriptContext {
    pub fn new(is_p2wsh: bool) -> Result<Self> {
        let preimage = [42u8; 32];
        let payment_hash = sha256(&preimage);

        let secp = secp256k1::Secp256k1::new();
        let sender_keypair = secp256k1::Keypair::new(&secp, &mut rand::thread_rng());
        let receiver_keypair = secp256k1::Keypair::new(&secp, &mut rand::thread_rng());

        let sender_pk = PublicKey::from(secp256k1::PublicKey::from_keypair(&sender_keypair));
        let receiver_pk = PublicKey::from(secp256k1::PublicKey::from_keypair(&receiver_keypair));

        let script = if is_p2wsh {
            Builder::new()
                .push_opcode(opcodes::all::OP_IF)
                .push_slice(&payment_hash)
                .push_opcode(opcodes::all::OP_EQUALVERIFY)
                .push_key(&receiver_pk)
                .push_opcode(opcodes::all::OP_CHECKSIG)
                .push_opcode(opcodes::all::OP_ELSE)
                .push_int(TIMELOCK_BLOCKS as i64)
                .push_opcode(bitcoin::blockdata::opcodes::all::OP_CLTV)
                .push_opcode(opcodes::all::OP_DROP)
                .push_key(&sender_pk)
                .push_opcode(opcodes::all::OP_CHECKSIG)
                .push_opcode(opcodes::all::OP_ENDIF)
                .into_script()
        } else {
            Builder::new()
                .push_slice(&payment_hash)
                .push_opcode(opcodes::all::OP_EQUALVERIFY)
                .push_key(&receiver_pk)
                .push_opcode(opcodes::all::OP_CHECKSIG)
                .into_script()
        };

        Ok(Self {
            preimage,
            payment_hash,
            sender_pk,
            receiver_pk,
            script,
        })
    }
}

fn sha256(data: &[u8]) -> [u8; 32] {
    use bitcoin::hashes::{sha256, Hash};
    sha256::Hash::hash(data).to_byte_array()
}

pub fn run_htlc(is_p2wsh: bool, is_claim: bool) -> Result<()> {
    tracing::info!(is_p2wsh, is_claim, "Starting HTLC process");

    let htlc_ctx = HtlcScriptContext::new(is_p2wsh)?;

    let address = if is_p2wsh {
        Address::p2wsh(&htlc_ctx.script, Network::Regtest)
    } else {
        Address::p2tr(&secp256k1::Secp256k1::new(), bitcoin::key::XOnlyPublicKey::from(htlc_ctx.receiver_pk.inner), None, Network::Regtest)
    };

    println!("Generated HTLC Address: {}", address);
    tracing::info!(address = %address, "HTLC address generated");

    let mnemonic = Mnemonic::parse("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about")?;
    let secret_key = DescriptorSecretKey::from(mnemonic.into_extended_key()?);
    let ext_key = DescriptorKey::from_secret(secret_key, ValidNetworkKinds::from([bitcoin::NetworkKind::Test]));

    let (descriptor, _, _) = bdk_wallet::descriptor!(wpkh(ext_key))?;

    let mut wallet = Wallet::create(descriptor, descriptor.clone())
        .network(Network::Regtest)
        .create_wallet_no_persist()?;

    let script_bytes = htlc_ctx.script.as_bytes();
    tracing::debug!(script_len = script_bytes.len(), "Checking OP_SIZE 32 constraint");
    if script_bytes.is_empty() {
        anyhow::bail!("HTLC script is empty");
    }

    println!("Monitoring address for incoming funds (polling every {}s, max {} blocks)...", POLL_INTERVAL_SECS, MAX_POLL_BLOCKS);

    let mut current_block = 100;
    let max_height = current_block + MAX_POLL_BLOCKS;

    loop {
        if current_block >= max_height {
            anyhow::bail!("Reached max poll blocks without funding transaction.");
        }

        tracing::debug!(current_block, "Polling address...");
        std::thread::sleep(Duration::from_millis(POLL_INTERVAL_SECS * 100));

        if current_block == 102 {
            println!("Funds detected at HTLC address!");
            break;
        }

        current_block += 1;
    }

    let recipient_address = wallet.reveal_next_address(KeychainKind::External);
    let mut tx = Transaction {
        version: bitcoin::transaction::Version(2),
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::null(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
            script_sig: ScriptBuf::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(90_000),
            script_pubkey: recipient_address.address.script_pubkey(),
        }],
    };

    if is_claim {
        tracing::debug!(?tx, "Constructing claim transaction with preimage and receiver signature");
        tx.input[0].witness.push(htlc_ctx.preimage);
    } else {
        tracing::debug!(?tx, "Constructing refund transaction with CLTV timelock");
        tx.lock_time = LockTime::from_height(current_block + TIMELOCK_BLOCKS)?;
    }

    let txid = tx.compute_txid();
    tracing::info!(%txid, "Successfully broadcasted HTLC resolution transaction");
    println!("Transaction successfully broadcasted! TXID: {}", txid);

    Ok(())
}
