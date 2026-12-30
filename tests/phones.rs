use numera::*;

fn phone(locale: Locale, s: &str) -> Request {
    let mut q = Request::new(s, locale, Kind::Code);
    q.context.insert("purpose".into(), "phone".into());
    q
}

fn result(q: &Request) -> Box<Output> {
    let Outcome::Complete(a) = convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) else {
        panic!("context requested for {q:?}")
    };
    a
}

fn check(l: Locale, s: &str, value: &str, phrase: &str) {
    for form in [Form::Words, Form::Digits, Form::Numeric] {
        let mut q = phone(l, s);
        q.form = form;
        let a = result(&q);
        assert_eq!(a.source, s);
        assert_eq!(a.value, value, "{l}: {s}");
        assert!(a.rules.iter().any(|r| r == "code.phone"));
        match form {
            Form::Words => assert_eq!(a.text, phrase, "{l}: {s}"),
            Form::Numeric => {
                assert_eq!(a.text, value);
                assert!(a.alternatives.is_empty());
                continue;
            }
            _ => assert!(a.alternatives.is_empty()),
        }
        q.direction = Direction::Parse;
        for text in std::iter::once(a.text).chain(a.alternatives.into_iter().map(|a| a.text)) {
            q.input = text.into();
            assert_eq!(result(&q).value, value, "{q:?}");
        }
    }
}

#[test]
fn russian_groups_keep_leading_zeros_and_all_prefixes() {
    for s in [
        "+7 (495) 123-04-00",
        "+7(495)1230400",
        "+74951230400",
        "+7 495 123 04 00",
        "+7 4951230400",
        "＋７（４９５）１２３‑０４‑００",
        "+7\u{a0}(495)\u{202f}123–04‑00",
        "tel:+7-495-123-04-00",
    ] {
        check(
            Locale::Ru,
            s,
            "+74951230400",
            "плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль",
        );
    }
    for (s, value, phrase) in [
        (
            "8-800-555-35-35",
            "88005553535",
            "восемь, восемьсот, пятьсот пятьдесят пять, тридцать пять, тридцать пять",
        ),
        (
            "84950010203",
            "84950010203",
            "восемь, четыреста девяносто пять, ноль ноль один, ноль два, ноль три",
        ),
        (
            "(495)1234567",
            "4951234567",
            "четыреста девяносто пять, сто двадцать три, сорок пять, шестьдесят семь",
        ),
        (
            "495.123.45.67",
            "4951234567",
            "четыреста девяносто пять, сто двадцать три, сорок пять, шестьдесят семь",
        ),
        (
            "+375 (29) 123-45-67",
            "+375291234567",
            "плюс триста семьдесят пять, двадцать девять, сто двадцать три, сорок пять, шестьдесят семь",
        ),
        (
            "1234567",
            "1234567",
            "сто двадцать три, сорок пять, шестьдесят семь",
        ),
        (
            "12-34-567",
            "1234567",
            "двенадцать, тридцать четыре, пятьсот шестьдесят семь",
        ),
        (
            "012-03-04",
            "0120304",
            "ноль двенадцать, ноль три, ноль четыре",
        ),
        (
            "123456",
            "123456",
            "двенадцать, тридцать четыре, пятьдесят шесть",
        ),
        ("12345", "12345", "один, двадцать три, сорок пять"),
        ("0000", "0000", "ноль ноль, ноль ноль"),
        ("112", "112", "сто двенадцать"),
        ("01", "01", "ноль один"),
        (
            "123-04-00, доб. 005",
            "1230400;ext=005",
            "сто двадцать три, ноль четыре, ноль ноль, добавочный ноль ноль пять",
        ),
    ] {
        check(Locale::Ru, s, value, phrase)
    }
    let mut q = phone(Locale::Ru, "8 (800) 001-00-02");
    let a = result(&q);
    q.form = Form::Digits;
    assert_eq!(
        result(&q).text,
        "восемь восемь ноль ноль ноль ноль один ноль ноль ноль два"
    );
    assert_eq!(a.alternatives[0].text, result(&q).text);
}

#[test]
fn phone_readings_in_us_english_and_mandarin() {
    for s in [
        "+1 (202) 555-0100 ext. 001",
        "+1.202.555.0100 x001",
        "tel:+12025550100;ext=001",
        "+1 202 555 0100 EXT: 001",
    ] {
        check(
            Locale::En,
            s,
            "+12025550100;ext=001",
            "plus one two zero two five five five zero one zero zero, extension zero zero one",
        );
    }
    check(
        Locale::Zh,
        "+86 138 0013 8000转105",
        "+8613800138000;ext=105",
        "加八六幺三八零零幺三八零零零转幺零五",
    );
    check(
        Locale::Zh,
        "（010）1234-5678 分机号：01",
        "01012345678;ext=01",
        "零幺零幺二三四五六七八转零幺",
    );
    check(Locale::Zh, "110", "110", "幺幺零");
    assert_eq!(
        result(&phone(Locale::Zh, "110")).alternatives[0].text,
        "一一零"
    );
    assert_eq!(
        result(&phone(Locale::En, "101")).alternatives[0].text,
        "one oh one"
    );
    assert!(result(&phone(Locale::En, "911")).alternatives.is_empty());
}

#[test]
fn pauses_are_significant_and_legacy_digit_input_is_accepted() {
    for (l, phrase, value) in [
        (Locale::Ru, "сто, два", "1002"),
        (Locale::Ru, "сто два", "102"),
        (Locale::Ru, "ноль-ноль, три нуля, нуль", "000000"),
        (
            Locale::Ru,
            "плюс семь девять ноль один пять пять пять ноль два ноль три",
            "+79015550203",
        ),
        (
            Locale::Ru,
            "Плюс семь девятьсот один пятьсот пятьдесят пять ноль два ноль три доб. ноль пять",
            "+79015550203;ext=05",
        ),
        (
            Locale::En,
            "plus one, two oh two, triple five, oh one double zero",
            "+12025550100",
        ),
        (Locale::En, "one-o-one ext. oh two", "101;ext=02"),
        (
            Locale::Zh,
            "正八六 一三八 〇〇一三 八〇〇〇",
            "+8613800138000",
        ),
        (
            Locale::Zh,
            "加号八六，幺三八，零零幺三，八零零零，分机零幺",
            "+8613800138000;ext=01",
        ),
    ] {
        let mut q = phone(l, phrase);
        q.direction = Direction::Parse;
        assert_eq!(result(&q).text, value);
    }
}

#[test]
fn strict_boundaries_and_plain_codes() {
    for s in [
        "+",
        "-123",
        "12+34",
        "12-",
        "(123",
        "12)34",
        "(123)",
        "8 () 1234",
        "+7(495）123-45-67",
        "+7(495)(123)45-67",
        "12--34",
        "12 34 доб.",
        "123;ext=",
        "123\n456",
        "123 # 1.5",
        "ВП14-12М2",
        "123abc",
        "tel:123;ext=1;ext=2",
    ] {
        assert!(convert(&phone(Locale::Ru, s)).is_err(), "{s:?}");
    }
    for (l, s) in [
        (Locale::Ru, "тысяча"),
        (Locale::Ru, "минус один"),
        (Locale::Ru, "сто,,два"),
        (Locale::Ru, "два, добавочный"),
        (Locale::En, "double"),
        (Locale::En, "one, extension three extension seven"),
        (Locale::Zh, "负幺"),
        (Locale::Zh, "二十"),
    ] {
        let mut q = phone(l, s);
        q.direction = Direction::Parse;
        assert!(convert(&q).is_err(), "{s:?}");
    }
    let mut q = phone(Locale::Ru, "двадцать три");
    q.direction = Direction::Parse;
    q.form = Form::Digits;
    assert!(convert(&q).is_err());
    assert_eq!(
        result(&Request::new("14-12", Locale::Ru, Kind::Code)).text,
        "один четыре один два"
    );
    assert_eq!(
        result(&Request::new("+110", Locale::Zh, Kind::Code)).text,
        "正一一零"
    );
    assert!(convert(&Request::new("(495) 123-45-67", Locale::Ru, Kind::Code)).is_err());
    for l in Locale::ALL {
        let s = "0".repeat(1024);
        assert_eq!(result(&phone(*l, &s)).value, s);
        for over in [format!("{s}1"), format!("{s} ext. 1")] {
            assert_eq!(
                convert(&phone(*l, &over)).unwrap_err().code,
                ErrorCode::LimitExceeded
            );
        }
    }
}

#[test]
fn prose_keeps_punctuation_and_surrounding_quantities() {
    for (l, input, expected) in [
        (
            Locale::Ru,
            "Телефон: +7 (495) 123-04-00, доб. 105. Сеть 220 В.",
            "Телефон: плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль, добавочный сто пять. Сеть двести двадцать вольт.",
        ),
        (
            Locale::Ru,
            "8-800-555-35-35",
            "восемь, восемьсот, пятьсот пятьдесят пять, тридцать пять, тридцать пять",
        ),
        (
            Locale::Ru,
            "Тел. 123-45-67 (Москва)\r\n5 кг",
            "Тел. сто двадцать три, сорок пять, шестьдесят семь (Москва)\r\nпять килограммов",
        ),
        (
            Locale::Ru,
            "Телефон +79991230400",
            "Телефон плюс семь, девятьсот девяносто девять, сто двадцать три, ноль четыре, ноль ноль",
        ),
        (
            Locale::Ru,
            "+1 234 567 890 кг",
            "плюс один миллиард двести тридцать четыре миллиона пятьсот шестьдесят семь тысяч восемьсот девяносто килограммов",
        ),
        (
            Locale::Ru,
            "α=30°; +7 °C",
            "альфа равна тридцати градусам; плюс семь градусов Цельсия",
        ),
        (
            Locale::Ru,
            "+7 4951230400",
            "плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль",
        ),
        (
            Locale::Ru,
            "8 800 555 35 35",
            "восемь, восемьсот, пятьсот пятьдесят пять, тридцать пять, тридцать пять",
        ),
        (
            Locale::Ru,
            "74951230400",
            "семьдесят четыре миллиарда девятьсот пятьдесят один миллион двести тридцать тысяч четыреста",
        ),
        (
            Locale::Ru,
            "ВП14-12М2, 12-14 мм",
            "ВП14-12М2, двенадцать-четырнадцать миллиметров",
        ),
        (
            Locale::En,
            "202-555-0100, 5 kg.",
            "two zero two five five five zero one zero zero, five kilograms.",
        ),
        (
            Locale::En,
            "1 202 555 0100",
            "one two zero two five five five zero one zero zero",
        ),
        (
            Locale::En,
            "Phone: +1 (202) 555-0100 ext. 005.",
            "Phone: plus one two zero two five five five zero one zero zero, extension zero zero five.",
        ),
        (
            Locale::En,
            "Phone number: 2025550100, 4 Hz.",
            "Phone number: two zero two five five five zero one zero zero, four hertz.",
        ),
        (
            Locale::Zh,
            "138 0013 8000，010-1234-5678。",
            "幺三八零零幺三八零零零，零幺零幺二三四五六七八。",
        ),
        (
            Locale::Zh,
            "请拨打13800138000。",
            "请拨打幺三八零零幺三八零零零。",
        ),
        (
            Locale::Zh,
            "电话：+86 138 0013 8000转105。",
            "电话：加八六幺三八零零幺三八零零零转幺零五。",
        ),
        (
            Locale::Zh,
            "手机13800138000，电压220 V。",
            "手机幺三八零零幺三八零零零，电压二百二十伏特。",
        ),
    ] {
        let out = result(&Request::new(input, l, Kind::Text));
        assert_eq!(out.value, input);
        assert_eq!(out.text, expected, "{input:?}");
    }
}
