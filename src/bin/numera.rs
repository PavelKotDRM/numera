use clap::{Args, Parser, Subcommand};
use numera::*;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = tr().cli_about(),
    after_help = examples_help()
)]
struct Cli {
    #[arg(long, global=true, help=tr().interface_choice(UiLanguage::ALL.iter().map(|l|l.as_str()).collect::<Vec<_>>().join(", ")))]
    ui_language: Option<UiLanguage>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = tr().cli_render())]
    Render(Conversion),
    #[command(about = tr().cli_parse())]
    Parse(Conversion),
    #[command(about = tr().cli_request())]
    Request {
        file: Option<PathBuf>,
        #[arg(long, help=tr().dict_cli())]
        dictionary: Option<PathBuf>,
    },
    #[command(about = tr().cli_batch())]
    Batch {
        file: Option<PathBuf>,
        #[arg(long, help=tr().dict_cli())]
        dictionary: Option<PathBuf>,
    },
    #[command(about = tr().dict_check())]
    CheckDictionary { file: PathBuf },
    #[command(about = tr().cli_schema())]
    Schema,
    #[command(about = tr().cli_catalog())]
    Catalog,
    #[command(about = tr().unit_dictionary())]
    Units {
        #[arg(default_value="",help=tr().unit_search())]
        query: String,
        #[arg(short,long,default_value="ru-RU",help=tr().reading_choice(choices(Locale::ALL)))]
        locale: Locale,
        #[arg(long,default_value_t=0,help=tr().unit_offset())]
        offset: usize,
    },
}

#[derive(Args)]
struct Conversion {
    #[arg(long, help=tr().dict_cli())]
    dictionary: Option<PathBuf>,
    #[arg(help=tr().cli_input())]
    #[arg(allow_negative_numbers = true)]
    input: String,
    #[arg(short, long, default_value = "ru-RU", help = tr().reading_choice(Locale::ALL.iter().map(|l|l.as_str()).collect::<Vec<_>>().join(", ")))]
    locale: Locale,
    #[arg(
        short,
        long,
        default_value = "integer",
        help = tr().cli_kind()
    )]
    kind: Kind,
    #[arg(
        short,
        long,
        default_value = "words",
        help = tr().cli_form(choices(Form::ALL))
    )]
    form: Form,
    #[arg(short, long, default_value = "source", help = tr().cli_mode())]
    mode: Mode,
    #[arg(
        long,
        help = tr().cli_syntax()
    )]
    syntax: Option<Syntax>,
    #[arg(short, long, help = tr().cli_context())]
    context: Option<String>,
    #[arg(
        long = "set",
        value_name = "KEY=VALUE",
        help = tr().cli_set()
    )]
    fields: Vec<String>,
    #[arg(long, help = tr().cli_plain())]
    plain: bool,
    #[arg(
        short,
        long,
        help = tr().cli_interactive()
    )]
    interactive: bool,
}

fn examples_help() -> String {
    format!(
        "{}\n  numera render -k expression -f mathml \"x^2+1\" --plain\n  numera render 12,50 -k decimal --plain\n  numera parse \"twenty-one\" -l en-US\n  numera render 4 -k ordinal -f mixed --set profile=citation\n  numera batch queries.jsonl",
        tr().examples()
    )
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorCode::InvalidFormat, message)
}
fn choices(items: &[impl ToString]) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn argument_error(e: &clap::Error) -> Error {
    use clap::error::{ContextKind, ErrorKind};
    let ui = tr();
    let field = |key| e.get(key).map(|v| v.to_string()).unwrap_or_default();
    let arg = field(ContextKind::InvalidArg);
    let detail = match e.kind() {
        ErrorKind::UnknownArgument => ui.cli_unknown_arg(&arg),
        ErrorKind::InvalidSubcommand => {
            ui.cli_unknown_command(field(ContextKind::InvalidSubcommand))
        }
        ErrorKind::MissingRequiredArgument => ui.cli_missing_arg(&arg),
        ErrorKind::ArgumentConflict => ui.cli_conflict(&arg),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => {
            let value = field(ContextKind::InvalidValue);
            let mut msg = if value.is_empty() {
                ui.cli_missing_arg(&arg)
            } else {
                ui.cli_value(value, &arg)
            };
            let options = match arg.split_whitespace().next() {
                Some("--kind") => choices(Kind::ALL),
                Some("--form") => choices(Form::ALL),
                Some("--mode") => choices(Mode::ALL),
                Some("--syntax") => choices(Syntax::ALL),
                Some("--locale") => choices(Locale::ALL),
                Some("--ui-language") => choices(UiLanguage::ALL),
                _ => field(ContextKind::ValidValue),
            };
            if !options.is_empty() {
                msg.push(' ');
                msg.push_str(&ui.cli_allowed(options));
            }
            msg
        }
        _ => String::new(),
    };
    invalid(format!("{} {}", detail, ui.cli_error()).trim_start())
}

fn io_error(error: io::Error) -> Error {
    invalid(tr().io_error(error))
}

fn print_json(data: &impl serde::Serialize) -> Result<(), Error> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, data).map_err(|e| invalid(e.to_string()))?;
    writeln!(out).map_err(io_error)
}

fn output(response: Response, plain: bool) -> Result<u8, Error> {
    let code = match &response {
        Response::Outcome(Outcome::Complete(data)) if plain => {
            writeln!(io::stdout().lock(), "{}", data.text).map_err(io_error)?;
            return Ok(0);
        }
        Response::Outcome(Outcome::Complete(_)) => 0,
        Response::Outcome(Outcome::NeedsContext { .. }) => 3,
        Response::Failure { .. } => 2,
    };
    print_json(&response)?;
    Ok(code)
}

fn single(args: Conversion, direction: Direction) -> Result<u8, Error> {
    let set = dictionaries(args.dictionary)?;
    let mut context: Context = if let Some(s) = args.context {
        parse_context(&s)?
    } else {
        Context::new()
    };
    for pair in args.fields {
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| invalid(tr().cli_key_value()))?;
        if let Some(old) = context.insert(key.into(), value.into())
            && old != value
        {
            return Err(Error::new(ErrorCode::Conflict, tr().duplicate_value()).at(key));
        }
    }
    let mut req = Request {
        input: args.input.into(),
        ui_language: None,
        locale: args.locale,
        kind: args.kind,
        form: args.form,
        mode: args.mode,
        syntax: args.syntax,
        direction,
        context,
        dictionaries: Vec::new(),
        float: None,
    };
    loop {
        let answer = set.convert(&req);
        if args.interactive
            && let Ok(Outcome::NeedsContext { fields, .. }) = &answer
        {
            for field in fields {
                eprint!(
                    "{} · {} [{}] > ",
                    field.field,
                    field.reason,
                    field.allowed.join(", ")
                );
                io::stderr().flush().map_err(io_error)?;
                let mut value = String::new();
                io::stdin()
                    .lock()
                    .take((limits::FIELD_BYTES + 2) as u64)
                    .read_line(&mut value)
                    .map_err(io_error)?;
                if value.trim().is_empty() {
                    return output(answer.into(), false);
                }
                req.context.insert(field.field.clone(), value.trim().into());
            }
        } else {
            return output(answer.into(), args.plain);
        }
    }
}

fn reader(file: Option<PathBuf>) -> Result<Box<dyn BufRead>, Error> {
    if let Some(path) = file {
        Ok(Box::new(BufReader::new(
            File::open(path).map_err(io_error)?,
        )))
    } else {
        Ok(Box::new(io::stdin().lock()))
    }
}

fn dictionaries(file: Option<PathBuf>) -> Result<DictionarySet, Error> {
    let Some(file) = file else {
        return Ok(DictionarySet::default());
    };
    DictionarySet::compile(&read_dictionaries(reader(Some(file))?)?)
}

fn batch(mut input: Box<dyn BufRead>, set: &DictionarySet) -> Result<u8, Error> {
    let mut buf = Vec::new();
    let mut code = 0;
    loop {
        buf.clear();
        // Keep only one bounded record. Drain an oversized line before reading the next.
        let read = input
            .by_ref()
            .take((limits::REQUEST_BYTES + 2) as u64)
            .read_until(b'\n', &mut buf)
            .map_err(io_error)?;
        if read == 0 {
            break;
        }
        if buf.last() == Some(&b'\n') {
            buf.pop();
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
        } else if read > limits::REQUEST_BYTES {
            input.skip_until(b'\n').map_err(io_error)?;
        }
        let status = output(
            parse_request(&buf).and_then(|q| set.convert(&q)).into(),
            false,
        )?;
        if status == 2 || code == 0 {
            code = status;
        }
    }
    Ok(code)
}

fn run() -> Result<u8, Error> {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) if !e.use_stderr() => {
            let ui = tr();
            let help = e
                .to_string()
                .replace("Usage:", ui.cli_usage())
                .replace("Commands:", ui.cli_commands())
                .replace("Arguments:", ui.cli_arguments())
                .replace("Options:", ui.cli_options())
                .replace(
                    "Print this message or the help of the given subcommand(s)",
                    ui.command_help(),
                )
                .replace("[default: ", &format!("[{} ", ui.cli_default()))
                .replace("Print help", ui.cli_help())
                .replace("Print version", ui.cli_version());
            write!(io::stdout().lock(), "{help}").map_err(io_error)?;
            return Ok(0);
        }
        Err(e) => return Err(argument_error(&e)),
    };
    match cli.command {
        Command::Render(args) => single(args, Direction::Render),
        Command::Parse(args) => single(args, Direction::Parse),
        Command::Request { file, dictionary } => {
            let set = dictionaries(dictionary)?;
            let mut buf = Vec::new();
            reader(file)?
                .take((limits::REQUEST_BYTES + 1) as u64)
                .read_to_end(&mut buf)
                .map_err(io_error)?;
            output(
                parse_request(&buf).and_then(|q| set.convert(&q)).into(),
                false,
            )
        }
        Command::Batch { file, dictionary } => batch(reader(file)?, &dictionaries(dictionary)?),
        Command::CheckDictionary { file } => {
            let list = read_dictionaries(reader(Some(file))?)?;
            print_json(&serde_json::json!({
                "dictionaries": list.len(),
                "enabled": list.iter().filter(|d| d.enabled).count(),
                "entries": list.iter().map(|d|d.entries.len()).sum::<usize>(),
            }))?;
            Ok(0)
        }
        Command::Schema => {
            print_json(&schemas())?;
            Ok(0)
        }
        Command::Catalog => {
            print_json(&catalog())?;
            Ok(0)
        }
        Command::Units {
            query,
            locale,
            offset,
        } => {
            print_json(&unit_page(locale, &query, offset)?)?;
            Ok(0)
        }
    }
}

// Help can short-circuit clap before a Cli value exists. Select its language
// early, leaving the full argument validation to the derived parser.
fn interface_language() -> UiLanguage {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let Some(arg) = arg.to_str() else { continue };
        if arg == "--" {
            break;
        }
        if arg == "--ui-language" {
            return args
                .next()
                .and_then(|v| v.to_str()?.parse().ok())
                .unwrap_or_default();
        }
        if let Some(tag) = arg.strip_prefix("--ui-language=") {
            return tag.parse().unwrap_or_default();
        }
    }
    UiLanguage::default()
}

fn main() -> ExitCode {
    match interface_language().with_current(run) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            let _ = output(Err(e).into(), false);
            ExitCode::from(2)
        }
    }
}
