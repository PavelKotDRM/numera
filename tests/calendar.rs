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

#[test]
fn clock_readings_in_all_three_languages() {
    for (input, value, ru, en, zh) in [
        (
            "8:05",
            "08:05",
            "восемь часов пять минут",
            "eight oh five AM",
            "八点零五分",
        ),
        (
            "０２：０５",
            "02:05",
            "два часа пять минут",
            "two oh five AM",
            "两点零五分",
        ),
        ("12:00 AM", "00:00", "полночь", "midnight", "午夜十二点整"),
        ("12:00 P.M.", "12:00", "полдень", "noon", "中午十二点整"),
        ("1:00pm", "13:00", "час дня", "one PM", "下午一点整"),
        (
            "09:00 AM",
            "09:00",
            "девять часов утра",
            "nine AM",
            "上午九点整",
        ),
        (
            "8:00 PM",
            "20:00",
            "восемь часов вечера",
            "eight PM",
            "晚上八点整",
        ),
        (
            "23:00",
            "23:00",
            "двадцать три часа",
            "eleven PM",
            "二十三点整",
        ),
        (
            "13:05:07",
            "13:05:07",
            "тринадцать часов пять минут семь секунд",
            "one oh five PM and seven seconds",
            "十三点零五分零七秒",
        ),
        (
            "14:05+03:00",
            "14:05+03:00",
            "четырнадцать часов пять минут UTC плюс три часа",
            "two oh five PM UTC plus three hours",
            "十四点零五分UTC正三小时",
        ),
        (
            "21:45:00-00:30",
            "21:45:00-00:30",
            "двадцать один час сорок пять минут ноль секунд UTC минус тридцать минут",
            "nine forty-five PM and zero seconds UTC minus thirty minutes",
            "二十一点四十五分零秒UTC负三十分钟",
        ),
    ] {
        for (locale, text) in [(Locale::Ru, ru), (Locale::En, en), (Locale::Zh, zh)] {
            let mut q = Request::new(input, locale, Kind::Time);
            let a = ok(&q);
            assert_eq!(a.source, input);
            assert_eq!(a.text, text);
            assert_eq!(a.value, value);
            q.input = text.into();
            q.direction = Direction::Parse;
            assert_eq!(ok(&q).value, value);
        }
    }
}

#[test]
fn spoken_clock_variants_and_older_saved_readings() {
    for (locale, words, value) in [
        (Locale::Ru, "девятнадцать ноль-ноль", "19:00"),
        (Locale::Ru, "девять часов ноль минут до полудня", "09:00"),
        (
            Locale::Ru,
            "два часа пять минут UTC плюс три часа ноль минут",
            "02:05+03:00",
        ),
        (Locale::En, "two hours five minutes", "02:05"),
        (
            Locale::En,
            "two hours five minutes PM UTC plus three hours zero minutes",
            "14:05+03:00",
        ),
        (Locale::En, "two oh five p.m.", "14:05"),
        (Locale::En, "twelve am", "00:00"),
        (Locale::En, "twelve o’clock PM", "12:00"),
        (Locale::Zh, "下午十二点整", "12:00"),
        (Locale::Zh, "晚上八点半", "20:30"),
        (Locale::Zh, "两点一刻", "02:15"),
        (Locale::Zh, "上午九点三刻", "09:45"),
    ] {
        let mut q = Request::new(words, locale, Kind::Time);
        q.direction = Direction::Parse;
        assert_eq!(ok(&q).value, value, "{q:?}");
    }
    for (l, s) in [
        (Locale::En, "thirteen PM"),
        (Locale::En, "two sixty AM"),
        (Locale::En, "noon UTC plus fifteen hours"),
        (Locale::Ru, "три часа утра ночи"),
        (Locale::Ru, "два часов"),
        (Locale::Zh, "二十四点整"),
        (Locale::Zh, "下午十三点半"),
    ] {
        let mut q = Request::new(s, l, Kind::Time);
        q.direction = Direction::Parse;
        assert!(convert(&q).is_err(), "{l}: {s}");
    }
    for s in [
        "1:5",
        "1:05:3",
        "25:00",
        "00:00PM",
        "12:60P.M.",
        "7:01pmUTC+14:01",
        "7:01:99",
    ] {
        assert!(
            convert(&Request::new(s, Locale::En, Kind::Time)).is_err(),
            "{s}"
        );
    }
}

#[test]
fn every_minute_round_trips_in_each_clock_system() {
    for &l in Locale::ALL {
        for clock in ["h12", "h24"] {
            for h in 0..24 {
                for m in 0..60 {
                    let input = format!("{h:02}:{m:02}");
                    let mut q = Request::new(input.as_str(), l, Kind::Time);
                    q.context.insert("clock".into(), clock.into());
                    let a = ok(&q);
                    assert_eq!(a.value, input);
                    assert!(a.rules.iter().any(|r| r == &format!("time.{clock}")));
                    if l == Locale::En && clock == "h24" {
                        match (h, m) {
                            (2, 5) => assert_eq!(a.text, "zero two zero five"),
                            (14, 0) => assert_eq!(a.text, "fourteen hundred"),
                            (21, 7) => assert_eq!(a.text, "twenty-one zero seven"),
                            _ => {}
                        }
                    }
                    q.input = a.text.into();
                    q.direction = Direction::Parse;
                    assert_eq!(ok(&q).value, input, "{q:?}");
                }
            }
        }
    }
}
