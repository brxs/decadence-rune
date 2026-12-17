use std::collections::HashSet;

use decadence_core::{
    angelic_readout, demon_by_mesh, demon_by_net_span, invoke_for_score, syzygy_for_pair,
    AvatarId, Card, ChannelingState, ClientMsg, Deck, DemonClass, GameConfig, GameEngine,
    GameError, GameEvent, GameMode, GamePhase, HostMsg, Rank, SeededRng, StationId, Suit,
    ATLANTEAN_CROSS, NUMOGRAM_SYZYGIES, PANDEMONIUM_MATRIX,
};

#[test]
fn canonical_decks_have_exact_counts_and_unique_cards() {
    let dec = Deck::canonical(GameMode::Decadence);
    assert_eq!(dec.remaining(), 36);
    assert_eq!(GameMode::Decadence.pair_target(), 10);
    let dec_set: HashSet<Card> = dec.cards().iter().copied().collect();
    assert_eq!(dec_set.len(), 36);
    assert!(dec_set.iter().all(|c| c.rank != Rank::Queen && (1..=9).contains(&c.value())));

    let sub = Deck::canonical(GameMode::Subdecadence);
    assert_eq!(sub.remaining(), 40);
    assert_eq!(GameMode::Subdecadence.pair_target(), 9);
    let sub_set: HashSet<Card> = sub.cards().iter().copied().collect();
    assert_eq!(sub_set.len(), 40);
    let queens: Vec<_> = sub_set.iter().filter(|c| c.rank == Rank::Queen).collect();
    assert_eq!(queens.len(), 4);
    assert!(queens.iter().all(|c| c.value() == 0));
}

#[test]
fn seeded_rng_is_deterministic() {
    let mut rng_a = SeededRng::new(0xDEAD_BEEF_CAFE_0045);
    let mut rng_b = SeededRng::new(0xDEAD_BEEF_CAFE_0045);
    let deck_a = Deck::shuffled(GameMode::Decadence, &mut rng_a);
    let deck_b = Deck::shuffled(GameMode::Decadence, &mut rng_b);
    assert_eq!(deck_a, deck_b);

    let mut rng_c = SeededRng::new(0x1234_5678_9ABC_DEF0);
    let deck_c = Deck::shuffled(GameMode::Decadence, &mut rng_c);
    assert_ne!(deck_a, deck_c);
}

#[test]
fn atlantean_cross_canonical_order_and_lore() {
    assert_eq!(ATLANTEAN_CROSS.len(), 5);
    let expected = [
        (StationId::MemoriesAndDreams, 9, "Upper-South", "Memories & Dreams", "Nunnil Ixor"),
        (StationId::CreativePower, 8, "East", "Creative Power", "Domu Loguhn"),
        (StationId::DestructivePower, 7, "West", "Destructive Power", "Hummpa Taddum"),
        (StationId::FarFuture, 6, "North", "Far Future", "Sattar Trixus"),
        (StationId::DeepPast, 5, "Deep-South", "Deep Past", "Metaka Metaka"),
    ];
    for (idx, (id, charge, dir, name, lord)) in expected.into_iter().enumerate() {
        let info = &ATLANTEAN_CROSS[idx];
        assert_eq!(info.id, id);
        assert_eq!(info.id.index(), idx);
        assert_eq!(info.id.number(), (idx + 1) as u8);
        assert_eq!(info.charge, charge);
        assert_eq!(info.direction, dir);
        assert_eq!(info.name, name);
        assert_eq!(info.domain_lord, lord);
    }
}

#[test]
fn numogram_syzygies_match_ccru_canon() {
    assert_eq!(NUMOGRAM_SYZYGIES.len(), 5);
    let checks = [
        (9, 0, "Uttunul", "Plex", 9, 9, 36),
        (8, 1, "Murrumur", "Surge", 7, 7, 29),
        (7, 2, "Oddubb", "Hold", 5, 5, 23),
        (6, 3, "Djynxx", "Warp", 3, 3, 18),
        (5, 4, "Katak", "Sink", 1, 1, 14),
    ];
    for (a, b, name, current, zone, diff, mesh) in checks {
        let s1 = syzygy_for_pair(a, b).expect("syzygy exists");
        let s2 = syzygy_for_pair(b, a).expect("order-independent lookup");
        assert_eq!(s1, s2);
        assert_eq!(s1.name, name);
        assert_eq!(s1.current, current);
        assert_eq!(s1.target_zone, zone);
        assert_eq!(s1.diff, diff);
        assert_eq!(s1.mesh, mesh);

        let demon = demon_by_mesh(mesh).expect("demon exists");
        assert_eq!(demon.name, name);
        assert!(demon.is_syzygy());
    }
    assert!(syzygy_for_pair(9, 1).is_none());
    assert!(syzygy_for_pair(5, 5).is_none());
}

#[test]
fn pandemonium_matrix_has_all_45_canonical_demons_and_classes() {
    assert_eq!(PANDEMONIUM_MATRIX.len(), 45);

    let is_time_circuit = |z: u8| matches!(z, 1 | 2 | 4 | 5 | 7 | 8);
    let mut amphi = 0;
    let mut cyclic = 0;
    let mut syz_chrono = 0;
    let mut chaotic = 0;
    let mut syz_xeno = 0;

    let mut seen_names = HashSet::new();
    for (idx, demon) in PANDEMONIUM_MATRIX.iter().enumerate() {
        assert_eq!(demon.mesh as usize, idx);
        assert!(seen_names.insert(demon.name), "duplicate demon {}", demon.name);

        let (high, low) = demon.net_span;
        assert!(low < high && high <= 9);
        let expected_mesh = (high as usize) * ((high as usize) - 1) / 2 + (low as usize);
        assert_eq!(expected_mesh, idx);
        assert_eq!(demon_by_net_span(high, low), Some(demon));
        assert_eq!(demon_by_net_span(low, high), Some(demon));

        let expected_class = match (is_time_circuit(high), is_time_circuit(low), high + low == 9) {
            (true, true, true) => DemonClass::SyzygeticChronodemon,
            (true, true, false) => DemonClass::CyclicChronodemon,
            (false, false, true) => DemonClass::SyzygeticXenodemon,
            (false, false, false) => DemonClass::ChaoticXenodemon,
            _ => DemonClass::Amphidemon,
        };
        assert_eq!(
            demon.class, expected_class,
            "class mismatch for Mesh-{:02} {}",
            demon.mesh, demon.name
        );

        match demon.class {
            DemonClass::Amphidemon => amphi += 1,
            DemonClass::CyclicChronodemon => cyclic += 1,
            DemonClass::SyzygeticChronodemon => syz_chrono += 1,
            DemonClass::ChaoticXenodemon => chaotic += 1,
            DemonClass::SyzygeticXenodemon => syz_xeno += 1,
        }
    }

    assert_eq!((amphi, cyclic, syz_chrono, chaotic, syz_xeno), (24, 12, 3, 4, 2));
    assert_eq!(PANDEMONIUM_MATRIX[0].name, "Lurgo");
    assert_eq!(PANDEMONIUM_MATRIX[0].net_span, (1, 0));
    assert_eq!(PANDEMONIUM_MATRIX[44].name, "Ummnu");
    assert_eq!(PANDEMONIUM_MATRIX[44].net_span, (9, 8));

    assert_eq!(invoke_for_score(0).name, "Lurgo");
    assert_eq!(invoke_for_score(-44).name, "Ummnu");
    assert_eq!(invoke_for_score(-99).name, "Ummnu");
    assert_eq!(invoke_for_score(10).name, "Lurgo");
}

#[test]
fn angelic_readout_computes_digital_root_and_orders() {
    let r0 = angelic_readout(0);
    assert_eq!(r0.digital_root, 0);
    assert_eq!(r0.index, 0);

    let r38 = angelic_readout(38);
    assert_eq!(r38.index, 38);
    assert_eq!(r38.digital_root, 2); // 3 + 8 = 11 -> 2
    assert!(r38.order.contains("Order III"));

    let r45 = angelic_readout(45);
    assert_eq!(r45.digital_root, 9);
    assert!(r45.order.contains("Order IV"));
}

#[test]
fn decadence_max_score_plus_38() {
    let mut engine = GameEngine::new("sess-max", 1);
    engine
        .join_player("p1".into(), "Adept".into(), AvatarId::OpticPyramid)
        .unwrap();

    // Set-1: 9, 9, 9, 9, 8; Set-2: 1, 1, 1, 1, 2 -> 4*|9-1| + |8-2| = 32 + 6 = +38
    let draw_order = vec![
        Card::new(Suit::Spades, Rank::Nine),
        Card::new(Suit::Hearts, Rank::Nine),
        Card::new(Suit::Diamonds, Rank::Nine),
        Card::new(Suit::Clubs, Rank::Nine),
        Card::new(Suit::Spades, Rank::Eight),
        Card::new(Suit::Spades, Rank::Ace),
        Card::new(Suit::Hearts, Rank::Ace),
        Card::new(Suit::Diamonds, Rank::Ace),
        Card::new(Suit::Clubs, Rank::Ace),
        Card::new(Suit::Spades, Rank::Two),
    ];
    engine
        .start_aeon_with_deck(Deck::from_draw_order(draw_order))
        .unwrap();

    // Solo player: auto-keeps turn across all 10 cards.
    for i in 0..10 {
        let events = engine.commit_channel("p1", None).unwrap();
        if i < 9 {
            assert_eq!(*engine.phase(), GamePhase::AwaitingChannel);
        } else {
            assert_eq!(*engine.phase(), GamePhase::RoundComplete);
            assert!(events.iter().any(|e| matches!(
                e,
                GameEvent::RoundSucceeded {
                    new_angelic_index: 38,
                    ..
                }
            )));
        }
    }

    assert_eq!(engine.aeon_angelic_index(), 38);
    let summary = engine.last_round_summary().unwrap();
    assert_eq!(summary.pairs_score, 38);
    assert_eq!(summary.unpaired_penalty, 0);
    assert_eq!(summary.round_score, 38);
    assert!(summary.invoked_demon.is_none());
}

#[test]
fn decadence_min_score_minus_44_invokes_mesh_44_ummnu() {
    let mut engine = GameEngine::new("sess-min", 2);
    engine
        .join_player("p1".into(), "Adept".into(), AvatarId::HangedNode)
        .unwrap();

    // Set-1: 9, 9, 9, 9, 8 (-44 total if unpaired)
    // Set-2: 3, 4, 5, 6, 7 (none pair with 9 or 8; unmatched Set-2 do NOT score negatively)
    let draw_order = vec![
        Card::new(Suit::Spades, Rank::Nine),
        Card::new(Suit::Hearts, Rank::Nine),
        Card::new(Suit::Diamonds, Rank::Nine),
        Card::new(Suit::Clubs, Rank::Nine),
        Card::new(Suit::Spades, Rank::Eight),
        Card::new(Suit::Spades, Rank::Three),
        Card::new(Suit::Spades, Rank::Four),
        Card::new(Suit::Spades, Rank::Five),
        Card::new(Suit::Spades, Rank::Six),
        Card::new(Suit::Spades, Rank::Seven),
    ];
    engine
        .start_aeon_with_deck(Deck::from_draw_order(draw_order))
        .unwrap();

    for _ in 0..10 {
        engine.commit_channel("p1", None).unwrap();
    }

    assert_eq!(*engine.phase(), GamePhase::AeonConcluded);
    assert_eq!(engine.unmatched_set2().len(), 5);
    let record = engine.oracle_record().unwrap();
    assert_eq!(record.terminating_round_score, -44);
    assert_eq!(record.invoked_demon.mesh, 44);
    assert_eq!(record.invoked_demon.name, "Ummnu");
    assert_eq!(record.invoked_demon.net_span, (9, 8));
    assert!(!record.termination_without_loss);
    assert_eq!(record.rounds_survived, 0);
    assert_eq!(record.total_rounds, 1);
}

#[test]
fn score_zero_invokes_mesh_00_lurgo_termination_without_loss() {
    let mut engine = GameEngine::new("sess-zero", 3);
    engine
        .join_player("p1".into(), "Adept".into(), AvatarId::AstrolabeGyro)
        .unwrap();

    // Set-1: 9, 8, 5, 5, 4
    // Set-2: 1 (pairs 9 -> +8), 2 (pairs 8 -> +6), 3, 4, 7 (unmatched)
    // Unpaired Set-1: 5 + 5 + 4 = -14 -> net = 14 - 14 = 0!
    let draw_order = vec![
        Card::new(Suit::Spades, Rank::Nine),
        Card::new(Suit::Spades, Rank::Eight),
        Card::new(Suit::Spades, Rank::Five),
        Card::new(Suit::Hearts, Rank::Five),
        Card::new(Suit::Spades, Rank::Four),
        Card::new(Suit::Hearts, Rank::Ace),
        Card::new(Suit::Hearts, Rank::Two),
        Card::new(Suit::Spades, Rank::Three),
        Card::new(Suit::Hearts, Rank::Four),
        Card::new(Suit::Spades, Rank::Seven),
    ];
    engine
        .start_aeon_with_deck(Deck::from_draw_order(draw_order))
        .unwrap();

    for _ in 0..10 {
        engine.commit_channel("p1", None).unwrap();
    }

    assert_eq!(*engine.phase(), GamePhase::AeonConcluded);
    let record = engine.oracle_record().unwrap();
    assert_eq!(record.terminating_round_score, 0);
    assert_eq!(record.invoked_demon.mesh, 0);
    assert_eq!(record.invoked_demon.name, "Lurgo");
    assert_eq!(record.invoked_demon.net_span, (1, 0));
    assert!(record.termination_without_loss);
}

#[test]
fn subdecadence_all_five_syzygies_and_max_plus_43() {
    let mut engine = GameEngine::new("sess-sub", 4);
    engine.set_mode(GameMode::Subdecadence).unwrap();
    engine
        .join_player("p1".into(), "Oracle".into(), AvatarId::DualHelixSig)
        .unwrap();

    // Round 1: All 5 canonical Numogram Syzygies: 9::0, 8::1, 7::2, 6::3, 5::4 -> 9+7+5+3+1 = +25
    let round1 = vec![
        Card::new(Suit::Spades, Rank::Nine),
        Card::new(Suit::Spades, Rank::Eight),
        Card::new(Suit::Spades, Rank::Seven),
        Card::new(Suit::Spades, Rank::Six),
        Card::new(Suit::Spades, Rank::Five),
        Card::new(Suit::Spades, Rank::Queen),
        Card::new(Suit::Spades, Rank::Ace),
        Card::new(Suit::Spades, Rank::Two),
        Card::new(Suit::Spades, Rank::Three),
        Card::new(Suit::Spades, Rank::Four),
    ];
    engine
        .start_aeon_with_deck(Deck::from_draw_order(round1))
        .unwrap();
    for _ in 0..10 {
        engine.commit_channel("p1", None).unwrap();
    }

    assert_eq!(*engine.phase(), GamePhase::RoundComplete);
    assert_eq!(engine.aeon_angelic_index(), 25);
    let names: Vec<_> = engine
        .stations()
        .iter()
        .map(|s| s.syzygy.as_ref().unwrap().name.as_str())
        .collect();
    assert_eq!(names, vec!["Uttunul", "Murrumur", "Oddubb", "Djynxx", "Katak"]);

    // Round 2 in same Aeon: Subdecadence max +43 (4x 9::0 + 1x 8::1 = 36 + 7 = 43)
    let round2 = vec![
        Card::new(Suit::Spades, Rank::Nine),
        Card::new(Suit::Hearts, Rank::Nine),
        Card::new(Suit::Diamonds, Rank::Nine),
        Card::new(Suit::Clubs, Rank::Nine),
        Card::new(Suit::Spades, Rank::Eight),
        Card::new(Suit::Spades, Rank::Queen),
        Card::new(Suit::Hearts, Rank::Queen),
        Card::new(Suit::Diamonds, Rank::Queen),
        Card::new(Suit::Clubs, Rank::Queen),
        Card::new(Suit::Spades, Rank::Ace),
    ];
    engine
        .start_next_round_with_deck(Deck::from_draw_order(round2))
        .unwrap();
    for _ in 0..10 {
        engine.commit_channel("p1", None).unwrap();
    }

    assert_eq!(*engine.phase(), GamePhase::RoundComplete);
    assert_eq!(engine.aeon_angelic_index(), 25 + 43);
    assert_eq!(engine.round_number(), 2);
}

#[test]
fn multiplayer_10_card_round_with_pass_conduit_and_volunteer_pulse() {
    let mut engine = GameEngine::new("sess-mp", 99);
    engine
        .join_player("alice".into(), "Alice".into(), AvatarId::HangedNode)
        .unwrap();
    engine
        .join_player("bob".into(), "Bob".into(), AvatarId::SplitCapacitor)
        .unwrap();
    engine
        .join_player("cora".into(), "Cora".into(), AvatarId::OwlDroneRadar)
        .unwrap();

    let draw_order = vec![
        Card::new(Suit::Spades, Rank::Nine),
        Card::new(Suit::Hearts, Rank::Eight),
        Card::new(Suit::Diamonds, Rank::Seven),
        Card::new(Suit::Clubs, Rank::Six),
        Card::new(Suit::Spades, Rank::Five),
        Card::new(Suit::Spades, Rank::Ace),
        Card::new(Suit::Hearts, Rank::Two),
        Card::new(Suit::Diamonds, Rank::Three),
        Card::new(Suit::Clubs, Rank::Four),
        Card::new(Suit::Hearts, Rank::Five),
    ];
    engine
        .start_aeon_with_deck(Deck::from_draw_order(draw_order))
        .unwrap();

    let order = ["alice", "bob", "cora"];
    for turn in 0..10 {
        let active = order[turn % 3];
        let next = order[(turn + 1) % 3];
        assert_eq!(engine.active_player_id(), Some(active));

        // Non-active player cannot channel
        let err = engine.commit_channel(next, None).unwrap_err();
        assert!(matches!(err, GameError::NotActivePlayer { .. }));

        // Volunteer pulse from next player
        engine.pulse_volunteer(next, true).unwrap();
        assert!(engine.players().iter().find(|p| p.id == next).unwrap().volunteering);

        // Live channeling telemetry
        let ch = engine.update_channel_progress(active, 0.72, -0.25).unwrap();
        assert_eq!(ch.card_slot_index, turn as u8);
        assert_eq!(ch.player_id, active);

        // Commit card
        engine.commit_channel(active, None).unwrap();

        if turn < 9 {
            assert_eq!(*engine.phase(), GamePhase::AwaitingPassConduit);
            engine.pass_conduit(active, next.to_string()).unwrap();
            assert_eq!(*engine.phase(), GamePhase::AwaitingChannel);
            // Volunteering flags clear on pass
            assert!(engine.players().iter().all(|p| !p.volunteering));
        } else {
            assert_eq!(*engine.phase(), GamePhase::RoundComplete);
        }
    }

    // Pairs: (9,1)=8, (8,2)=6, (7,3)=4, (6,4)=2, (5,5)=0 -> total = +20
    assert_eq!(engine.aeon_angelic_index(), 20);
}

#[test]
fn ambiguous_station_choice_supports_explicit_and_prompt_modes() {
    let mut engine = GameEngine::with_config(
        "sess-choice",
        7,
        GameConfig {
            prompt_on_ambiguous_pair: true,
        },
    );
    engine
        .join_player("p1".into(), "Seer".into(), AvatarId::OpticPyramid)
        .unwrap();

    // Two 9s on Station 1 and Station 3. Set-2 Ace matches both!
    let draw_order = vec![
        Card::new(Suit::Spades, Rank::Nine),   // Station 1
        Card::new(Suit::Spades, Rank::Two),    // Station 2
        Card::new(Suit::Hearts, Rank::Nine),   // Station 3
        Card::new(Suit::Spades, Rank::Four),   // Station 4
        Card::new(Suit::Spades, Rank::Five),   // Station 5
        Card::new(Suit::Spades, Rank::Ace),    // Set-2 #1 -> matches Station 1 & Station 3
        Card::new(Suit::Spades, Rank::Three),
        Card::new(Suit::Hearts, Rank::Three),
        Card::new(Suit::Diamonds, Rank::Three),
        Card::new(Suit::Clubs, Rank::Three),
    ];
    engine
        .start_aeon_with_deck(Deck::from_draw_order(draw_order))
        .unwrap();

    // Channel 5 Set-1 cards
    for _ in 0..5 {
        engine.commit_channel("p1", None).unwrap();
    }

    // Channel Set-2 #1 without pre-selected station -> pauses in AwaitingStationChoice
    let events = engine.commit_channel("p1", None).unwrap();
    assert!(matches!(
        engine.phase(),
        GamePhase::AwaitingStationChoice {
            default_station: StationId::MemoriesAndDreams,
            ..
        }
    ));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::StationChoiceRequired { .. })));

    // Invalid station rejected
    let err = engine
        .choose_station("p1", Some(StationId::CreativePower))
        .unwrap_err();
    assert_eq!(err, GameError::InvalidStationChoice(StationId::CreativePower));

    // Explicit choice of Station 3 succeeds
    engine
        .choose_station("p1", Some(StationId::DestructivePower))
        .unwrap();
    assert!(engine.stations()[StationId::MemoriesAndDreams.index()]
        .paired_set2_card
        .is_none());
    assert!(engine.stations()[StationId::DestructivePower.index()]
        .paired_set2_card
        .is_some());
    assert_eq!(*engine.phase(), GamePhase::AwaitingChannel);
}

#[test]
fn wire_protocol_and_snapshot_serde_roundtrip() {
    let mut engine = GameEngine::new("sess-serde", 42);
    engine
        .join_player("p1".into(), "Nyx".into(), AvatarId::OwlDroneRadar)
        .unwrap();
    engine.start_aeon().unwrap();
    let ch = engine.update_channel_progress("p1", 0.5, 0.25).unwrap();
    let snap = engine.snapshot();

    let client_msgs = vec![
        ClientMsg::Join {
            player_id: "p1".into(),
            name: "Nyx".into(),
            avatar: AvatarId::OwlDroneRadar,
        },
        ClientMsg::ChannelProgress {
            progress: 0.85,
            tilt_x: -0.15,
        },
        ClientMsg::CommitChannel {
            station_choice: Some(StationId::FarFuture),
        },
        ClientMsg::ChooseStation { station: None },
        ClientMsg::PassConduit {
            next_player_id: "p2".into(),
        },
        ClientMsg::PulseVolunteer { active: true },
        ClientMsg::Ping { seq: 12 },
    ];
    for msg in client_msgs {
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: ClientMsg = serde_json::from_str(&json).unwrap();
        assert_eq!(msg, decoded);
    }

    let host_msgs = vec![
        HostMsg::Welcome {
            session_id: "sess-serde".into(),
            your_player_id: "p1".into(),
            snapshot: snap.clone(),
        },
        HostMsg::Snapshot(snap),
        HostMsg::ChannelingUpdate(Some(ChannelingState { ..ch })),
        HostMsg::Error {
            code: "INVALID_PHASE".into(),
            message: "not allowed".into(),
        },
        HostMsg::Pong { seq: 12 },
    ];
    for msg in host_msgs {
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: HostMsg = serde_json::from_str(&json).unwrap();
        assert_eq!(msg, decoded);
    }
}
