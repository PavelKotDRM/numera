use numera::*;

fn ok(q: &Request) -> Box<Output> {
    match convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) {
        Outcome::Complete(a) => a,
        x => panic!("{q:?}: {x:?}"),
    }
}

#[test]
fn ambiguous_dates_and_leap_years() {
    for &l in Locale::ALL {
        if !forms(Kind::Date, l, Direction::Parse).contains(&Form::Words) {
            continue;
        }
        let mut q = Request::new("03/04/2025", l, Kind::Date);
        let err = convert(&q).unwrap_err();
        assert_eq!(err.code, ErrorCode::Ambiguous);
        assert_eq!(err.candidates[0].value, "2025-04-03");
        assert_eq!(err.candidates[1].value, "2025-03-04");
        q.context.insert("date_order".into(), "mdy".into());
        assert_eq!(ok(&q).value, "2025-03-04");
        for bad in [
            "1900-02-29",
            "2023-02-29",
            "0000-01-01",
            "2024-04-31",
            "2024-00-01",
            "01.13.2024",
            "32/10/2024",
            "01/02/03",
        ] {
            assert!(convert(&Request::new(bad, l, Kind::Date)).is_err(), "{bad}");
        }
        for s in [
            "2000-02-29",
            "12/31/2026",
            "29.02.2024",
            "0001-01-01",
            "2024年2月1日",
            "1000-05-04",
            "1999-12-31",
            "9999-12-31",
        ] {
            let mut q = Request::new(s, l, Kind::Date);
            let d = ok(&q);
            q.direction = Direction::Parse;
            q.input = d.text.into();
            assert_eq!(ok(&q).value, d.value, "{s}");
        }
    }
}

#[test]
fn zone_conflicts() {
    let mut q = Request::new("09:00Z", Locale::En, Kind::Time);
    q.context.insert("timezone".into(), "+03:00".into());
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::Conflict);
    q.input = "09:00".into();
    assert_eq!(ok(&q).value, "09:00+03:00");
    for bad in [
        "13:40 PM",
        "00:00 AM",
        "24:00",
        "03:60",
        "12:00:60",
        "23:59+14:01",
        "12:34 EST",
        "12:00:",
        "12:00:10:20",
    ] {
        assert!(
            convert(&Request::new(bad, Locale::En, Kind::Time)).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn hours_and_offsets() {
    for &l in Locale::ALL {
        if !forms(Kind::Time, l, Direction::Parse).contains(&Form::Words) {
            continue;
        }
        for (s, value) in [
            ("00:00", "00:00"),
            ("02:05", "02:05"),
            ("21:22:13Z", "21:22:13Z"),
            ("12:05 AM", "00:05"),
            ("12:05 PM", "12:05"),
            ("2:01 PM UTC+03:30", "14:01+03:30"),
            ("20:35:01-04:00", "20:35:01-04:00"),
            ("23:59:59+14:00", "23:59:59+14:00"),
        ] {
            let mut q = Request::new(s, l, Kind::Time);
            let a = ok(&q);
            assert_eq!(a.value, value);
            q.input = a.text.into();
            q.direction = Direction::Parse;
            assert_eq!(ok(&q).value, value);
        }
    }
}
