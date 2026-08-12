use cs492_concur_homework::{Art, SequentialMap};

mod map_test;

#[test]
fn art_smoke() {
    let mut art = Art::new();
    assert!(art.insert("aa", 42).is_ok());
    assert!(art.insert("bb", 37).is_ok());
    assert_eq!(art.lookup("bb"), Some(&37));
    assert_eq!(art.delete("aa"), Ok(42));
    assert_eq!(art.delete("aa"), Err(()));
}

#[test]
fn art_regression_long_key() {
    let mut art = Art::<usize>::new();
    assert!(art
        .insert(
            "QRPnF2LvyOTg8CE2hg4bEHYQud6Y0igrypmOoLo6olwRmo6x4E4J9BVyo0LrmbjBagtVHVdL",
            10102680306753076321
        )
        .is_ok());
    assert_eq!(
        art.lookup("QRPnF2LvyOTg8CE2hg4bEHYQud6Y0igrypmOoLo6olwRmo6x4E4J9BVyo0LrmbjBagtVHVdL"),
        Some(&10102680306753076321)
    );
}

#[test]
fn art_regression_lookup_single_key() {
    let mut art = Art::<usize>::new();
    assert!(art.insert("AA", 2).is_ok());
    assert!(art.insert("AB", 2).is_ok());
    assert!(art.insert("A", 1).is_ok());
    assert_eq!(art.lookup("A"), Some(&1));
}

#[test]
fn art_regression_shared_prefix() {
    let mut art = Art::<usize>::new();
    assert!(art.insert("abc", 1).is_ok());
    assert!(art.insert("abd", 2).is_ok());
    assert!(art.insert("ab", 3).is_ok());
    assert_eq!(art.lookup("ab"), Some(&3));
    assert_eq!(art.lookup("abc"), Some(&1));
    assert_eq!(art.lookup("abd"), Some(&2));
}

#[test]
fn art_regression_delete_after_enlarge() {
    let mut art = Art::<usize>::new();
    assert!(art.insert("AA", 2).is_ok());
    assert!(art.insert("AB", 3).is_ok());
    assert!(art.insert("AC", 3).is_ok());
    assert!(art.insert("AD", 3).is_ok());
    assert!(art.insert("A", 1).is_ok());
    assert!(art.delete("A").is_ok());
}

#[test]
fn art_regression_all_node_capacities() {
    let mut art = Art::<usize>::new();
    let keys = (0..=u8::MAX)
        .filter(|byte| *byte != 0xfe && *byte != 0xff)
        .map(|byte| format!("A{}", char::from(byte)))
        .collect::<Vec<_>>();

    for (index, key) in keys.iter().enumerate() {
        assert!(art.insert(key, index).is_ok());
    }

    for (index, key) in keys.iter().enumerate() {
        assert_eq!(art.lookup(key), Some(&index));
    }

    for (index, key) in keys.iter().enumerate() {
        assert_eq!(art.delete(key), Ok(index));
        assert_eq!(art.lookup(key), None);
    }
}

#[test]
fn art_regression_randomized_against_hashmap() {
    use rand::{Rng, SeedableRng};
    use rand::rngs::StdRng;
    use std::collections::HashMap;

    let mut rng = StdRng::seed_from_u64(2026);
    let mut art = Art::<usize>::new();
    let mut expected = HashMap::<String, usize>::new();

    for _ in 0..300 {
        let op = rng.gen_range(0, 4);
        let key = match rng.gen_range(0, 8) {
            0 => "".to_string(),
            1 => "A".to_string(),
            2 => "AA".to_string(),
            3 => "AB".to_string(),
            4 => "abc".to_string(),
            5 => "abd".to_string(),
            6 => format!("{}{}", "a".repeat(rng.gen_range(1, 5)), rng.gen::<u32>()),
            _ => (0..rng.gen_range(1, 10))
                .map(|_| (b'a' + rng.gen_range(0, 26)) as char)
                .collect(),
        };

        match op {
            0 => {
                let value = rng.gen::<usize>();
                let prev = expected.get(&key).copied();
                let res = art.insert(&key, value);
                match res {
                    Ok(_) => {
                        assert!(prev.is_none());
                        expected.insert(key.clone(), value);
                    }
                    Err((existing, _)) => {
                        assert_eq!(prev, Some(*existing));
                    }
                }
            }
            1 => {
                let got = art.lookup(&key);
                let exp = expected.get(&key);
                assert_eq!(got, exp);
            }
            2 => {
                let res = art.delete(&key);
                let exp = expected.remove(&key);
                assert_eq!(res, exp.ok_or(()));
            }
            _ => {
                let value = rng.gen::<usize>();
                let prev = expected.get(&key).copied();
                let res = art.insert(&key, value);
                match res {
                    Ok(_) => {
                        assert!(prev.is_none());
                        expected.insert(key.clone(), value);
                    }
                    Err((existing, _)) => {
                        assert_eq!(prev, Some(*existing));
                    }
                }
            }
        }
    }
}

#[test]
fn art_stress() {
    map_test::stress_sequential::<str, Art<usize>>();
}
