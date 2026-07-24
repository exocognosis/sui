// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::{
    base_types::SuiAddress,
    digests::{ChainIdentifier, CheckpointDigest},
    error::UserInputError,
    programmable_transaction_builder::ProgrammableTransactionBuilder,
    transaction::{GasData, TransactionDataV1, TransactionExpiration, TransactionKind},
};
use sui_protocol_config::ProtocolConfig;

fn tx_with_allowed_proposers(allowed_proposers: Vec<u32>) -> TransactionDataV1 {
    let sender = SuiAddress::random_for_testing_only();
    TransactionDataV1 {
        kind: TransactionKind::ProgrammableTransaction(
            ProgrammableTransactionBuilder::new().finish(),
        ),
        sender,
        gas_data: GasData {
            payment: vec![random_object_ref()],
            owner: sender,
            price: 1000,
            budget: 1_000_000,
        },
        expiration: TransactionExpiration::Validity {
            min_epoch: Some(0),
            max_epoch: Some(0),
            min_timestamp: None,
            max_timestamp: None,
            chain: ChainIdentifier::from(CheckpointDigest::default()),
            nonce: 123,
            allowed_proposers,
        },
    }
}

#[test]
fn test_validity_expiration_requires_feature_flag() {
    let mut config = ProtocolConfig::get_for_max_version_UNSAFE();
    config.set_allowed_proposers_for_testing(false);

    let tx = tx_with_allowed_proposers(vec![0, 3]);
    let err = tx
        .validity_check(&TxValidityCheckContext::from_cfg_for_testing(&config))
        .unwrap_err();
    assert!(
        matches!(
            err.into_inner(),
            SuiErrorKind::UserInputError {
                error: UserInputError::Unsupported(_)
            }
        ),
        "expected Unsupported when allowed_proposers is disabled"
    );

    config.set_allowed_proposers_for_testing(true);
    tx.validity_check(&TxValidityCheckContext::from_cfg_for_testing(&config))
        .unwrap();
}

#[test]
fn test_allowed_proposers_must_be_canonical() {
    let mut config = ProtocolConfig::get_for_max_version_UNSAFE();
    config.set_allowed_proposers_for_testing(true);

    for proposers in [vec![], vec![1, 1], vec![2, 1]] {
        let tx = tx_with_allowed_proposers(proposers.clone());
        let err = tx
            .validity_check(&TxValidityCheckContext::from_cfg_for_testing(&config))
            .unwrap_err();
        assert!(
            matches!(
                err.into_inner(),
                SuiErrorKind::UserInputError {
                    error: UserInputError::InvalidExpiration { .. }
                }
            ),
            "expected InvalidExpiration for allowed_proposers {proposers:?}"
        );
    }
}

#[test]
fn test_validity_expiration_checks_epoch_range() {
    let mut config = ProtocolConfig::get_for_max_version_UNSAFE();
    config.set_allowed_proposers_for_testing(true);

    let mut tx = tx_with_allowed_proposers(vec![0]);
    let TransactionExpiration::Validity { max_epoch, .. } = &mut tx.expiration else {
        panic!("expected Validity expiration");
    };
    *max_epoch = Some(0);

    let context = TxValidityCheckContext {
        config: &config,
        epoch: 1,
        chain_identifier: ChainIdentifier::default(),
        reference_gas_price: 1000,
    };
    assert!(matches!(
        tx.validity_check(&context).unwrap_err().into_inner(),
        SuiErrorKind::TransactionExpired
    ));
}

#[test]
fn test_is_allowed_proposer() {
    let expiration = TransactionExpiration::Validity {
        min_epoch: Some(0),
        max_epoch: Some(0),
        min_timestamp: None,
        max_timestamp: None,
        chain: ChainIdentifier::default(),
        nonce: 0,
        allowed_proposers: vec![1, 3],
    };
    assert!(!expiration.is_allowed_proposer(0));
    assert!(expiration.is_allowed_proposer(1));
    assert!(!expiration.is_allowed_proposer(2));
    assert!(expiration.is_allowed_proposer(3));

    // Variants without a proposer restriction allow any proposer.
    assert!(TransactionExpiration::None.is_allowed_proposer(7));
    assert!(TransactionExpiration::Epoch(1).is_allowed_proposer(7));
}

#[test]
fn test_validity_expiration_is_replay_protected() {
    let make = |min_epoch, max_epoch| TransactionExpiration::Validity {
        min_epoch: Some(min_epoch),
        max_epoch: Some(max_epoch),
        min_timestamp: None,
        max_timestamp: None,
        chain: ChainIdentifier::default(),
        nonce: 0,
        allowed_proposers: vec![0],
    };
    assert!(make(5, 5).is_replay_protected());
    assert!(make(5, 6).is_replay_protected());
    assert!(!make(5, 7).is_replay_protected());
}
