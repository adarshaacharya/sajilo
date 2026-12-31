//! One question to the model, and what came back.
//!
//! The model server speaks the usual chat format, and Rig speaks it for us.
//! Nothing outside this file knows about Rig. It doesn't run anything the
//! model names, and it doesn't check it either: that is [`super::reading`]
//! and [`crate::assistant::meant`].

use std::path::Path;
use std::time::Duration;

use rig::Model;
use rig::completion::{CompletionRequest, FinishReason, ToolDefinition};
use rig::error::ProviderError;
use rig::message::{
    AssistantContent, AssistantMessage, Message, ToolChoice, ToolName, ToolResultContent,
};
use rig::providers::llamacpp;
use rig::providers::llamacpp::extension::LlamaCppOptions;
use rig::providers::openai::OpenAIConfig;
use rig::providers::openai::wire::{BodyRewrite, Chat, Dialect, LLAMACPP};
use rig::rig_reqwest::{ReqwestClient, reqwest};
use sajilo_core::letters::Reply;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::server::Address;
use crate::assistant::steps::{Call, Step};

/// What the model was trained to be told, word for word; see
/// `data/assistant/README.md`.
const INSTRUCTIONS: &str = include_str!("../../../../../../data/assistant/instructions.txt");
pub const TOOLS: &str = include_str!("../../../../../../data/assistant/tools.json");
/// What [`LETTERS`] was trained on, around the sentence. Not through the
/// server's chat format, which adds things that the training never had.
const WRITE_AGAIN: [&str; 2] = [
    "<|turn>system\nWrite the sentence again. English words in English letters, \
     everything else exactly as it is.<turn|>\n<|turn>user\n",
    "<turn|>\n<|turn>model\n",
];
/// Far more than any answer needs. It only ends a reply that never would.
const MOST_WORD_PIECES: u64 = 500;

/// Actions that need something already saved.
pub const ON_SAVED: [&str; 2] = ["change_plan", "remove_item"];

/// Which actions the model is shown.
///
/// Each list keeps a slot of its own in the server's memory. The list is
/// thousands of word pieces long, and a question put in the other list's slot
/// would have all of them read again: seconds instead of a fraction of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    All,
    /// All but [`ON_SAVED`].
    NothingSaved,
    /// All, and it has to name one of them: what it would pick if saying that
    /// it didn't understand weren't an answer.
    AllAndOneIsRight,
    /// All, and how sure it is of its answer is wanted too.
    AllAndHowSure,
}

impl Shown {
    /// How many lists there are, each with a slot of its own.
    pub const LISTS: usize = 2;

    /// Which of them it is.
    pub const fn list(self) -> u8 {
        match self {
            Self::All | Self::AllAndOneIsRight | Self::AllAndHowSure => 0,
            Self::NothingSaved => 1,
        }
    }

    /// The same list, with nothing else wanted.
    pub const fn list_alone(self) -> Self {
        match self {
            Self::All | Self::AllAndOneIsRight | Self::AllAndHowSure => Self::All,
            Self::NothingSaved => Self::NothingSaved,
        }
    }

    const fn hidden(self) -> &'static [&'static str] {
        match self {
            Self::All | Self::AllAndOneIsRight | Self::AllAndHowSure => &[],
            Self::NothingSaved => &ON_SAVED,
        }
    }
}

/// The model's whole reply.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    pub calls: Vec<Call>,
    /// What it said besides, or in place of, an action.
    pub word: String,
    /// How likely it found the whole of its reply, from 0 to 1, where that was
    /// asked for with [`Shown::AllAndHowSure`].
    pub sure: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// The server went away before it answered.
    Gone(String),
    /// It is there and never answered.
    TooLong,
    /// It answered with an error.
    Refused(String),
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gone(why) => write!(f, "The assistant's model stopped: {why}"),
            Self::TooLong => f.write_str("The assistant's model took too long."),
            Self::Refused(why) => write!(f, "The assistant's model couldn't answer: {why}"),
        }
    }
}

/// Rig sends the instructions as a list of parts, and the model's own format
/// then puts a space after them that its training never had: enough to change
/// some answers. Rig has no setting for it. The rewrite it keeps for another
/// provider happens to send plain text, so that one is borrowed here; the
/// test below would notice if it ever did anything else.
static PLAIN_TEXT: Dialect = {
    let mut dialect = LLAMACPP;
    dialect.quirks.rewrite = BodyRewrite::Perplexity;
    dialect
};

/// What a model has to be told: its instructions, and the actions it can name.
/// They belong to the model, so a release can bring its own.
#[derive(Deserialize)]
pub struct Words {
    instructions: String,
    tools: Vec<Tool>,
}

#[derive(Deserialize)]
struct Tool {
    name: String,
    description: String,
    parameters: Value,
}

impl Words {
    /// The ones built into Sajilo.
    pub fn built_in() -> Result<Self, String> {
        Ok(Self {
            instructions: INSTRUCTIONS.to_owned(),
            tools: serde_json::from_str(TOOLS).map_err(|error| error.to_string())?,
        })
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())
    }

    /// All of them, to tell one release's from another's.
    pub fn text(&self) -> String {
        let tools: Vec<_> = self
            .tools
            .iter()
            .map(|tool| json!([tool.name, tool.description, tool.parameters]))
            .collect();
        json!([self.instructions, tools]).to_string()
    }
}

/// The files the server was given to put on top of the model, by their numbers
/// there. With both, it puts both on unless a request says which.
const TRAINED: usize = 0;
const LETTERS: usize = 1;

pub struct Asker {
    /// The server has [`LETTERS`] too.
    letters: bool,
    runtime: Runtime,
    http: reqwest::Client,
    instructions: String,
    tools: Vec<ToolDefinition>,
    patience: Duration,
}

impl Asker {
    /// `patience` is how long an answer may take.
    pub fn new(words: Words, letters: bool, patience: Duration) -> Result<Self, String> {
        // An error means that it was said already.
        let _ = rustls::crypto::ring::default_provider().install_default();
        Ok(Self {
            letters,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?,
            // Never through a proxy: the server is on this computer, and the
            // request is nobody else's to see.
            http: reqwest::Client::builder()
                .no_proxy()
                // A line of its own for each question. The server closes one that
                // is idle for a few seconds, and nothing here would notice
                // before the next question was already lost on it.
                .pool_max_idle_per_host(0)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|error| error.to_string())?,
            instructions: words.instructions,
            tools: words
                .tools
                .into_iter()
                .map(|tool| {
                    let name = ToolName::new(tool.name).map_err(|error| error.to_string())?;
                    Ok(ToolDefinition::new(name, tool.description, tool.parameters))
                })
                .collect::<Result<_, String>>()?,
            patience,
        })
    }

    /// Asks about one request, of which `done` is over already. Waits for the
    /// answer: not for the main thread.
    pub fn ask(
        &self,
        at: &Address,
        request: &str,
        done: &[Step],
        shown: Shown,
    ) -> Result<Said, Trouble> {
        self.ask_within(self.patience, at, request, done, shown)
    }

    /// The same, for as long as `patience`.
    pub fn ask_within(
        &self,
        patience: Duration,
        at: &Address,
        request: &str,
        done: &[Step],
        shown: Shown,
    ) -> Result<Said, Trouble> {
        let mut config = OpenAIConfig::with_key(&PLAIN_TEXT, at.key.clone());
        config.base_url = format!("{}/v1", at.url);
        let model: Model<Chat> = config
            .connect(ReqwestClient::from(self.http.clone()))
            .chat(llamacpp::LLAMA_CPP);
        let mut told = told(request, done).map_err(Trouble::Refused)?;
        // Rig takes the last message apart from the ones before it.
        let last = told.pop().unwrap_or_else(|| Message::user(request));
        let question = CompletionRequest::new(last)
            .messages(told)
            .preamble(self.instructions.clone())
            .tools(
                self.tools
                    .iter()
                    .filter(|tool| !shown.hidden().contains(&tool.name.as_str()))
                    .cloned(),
            )
            .temperature(0.0)
            .max_tokens(MOST_WORD_PIECES)
            .provider_option(LlamaCppOptions::new().id_slot(i32::from(shown.list())));
        let question = if self.letters {
            question.additional_params(json!({ "lora": only(TRAINED) }))
        } else {
            question
        };
        let question = match shown {
            Shown::AllAndOneIsRight => question.tool_choice(ToolChoice::Required),
            Shown::AllAndHowSure => {
                question.additional_params(json!({ "logprobs": true, "top_logprobs": 1 }))
            }
            Shown::All | Shown::NothingSaved => question,
        };
        let reply = self
            .runtime
            .block_on(async { tokio::time::timeout(patience, model.call(question)).await })
            .map_err(|_| Trouble::TooLong)?
            .map_err(|error| match error {
                ProviderError::Http(error) => Trouble::Gone(error.to_string()),
                error => Trouble::Refused(error.to_string()),
            })?;
        // Rig closes the brackets of a call that is broken or was cut short,
        // and hands it over. Half a title is not what was asked for.
        if reply.finish_reason() == Some(FinishReason::Length)
            || reply.unfinished_calls().next().is_some()
            || reply
                .tool_calls()
                .any(|call| call.function.invalid_arguments.is_some())
        {
            return Ok(Said::default());
        }
        Ok(Said {
            sure: how_sure(&reply.raw),
            calls: reply
                .tool_calls()
                .map(|call| Call {
                    name: call.function.name.to_string(),
                    args: call.function.arguments.clone(),
                })
                .collect(),
            word: reply.text().trim().to_owned(),
        })
    }
}

/// What llama.cpp's server can do besides answering.
impl Asker {
    /// Has it "save" what it made of a list to `file`, or "restore" that. The
    /// file is in the folder it was started in.
    pub fn list(
        &self,
        at: &Address,
        shown: Shown,
        action: &str,
        file: &str,
    ) -> Result<(), Trouble> {
        self.tell(
            at,
            &format!("/slots/{}?action={action}", shown.list()),
            &json!({ "filename": file }),
        )
    }

    /// `sentence` once more, with its English words in English letters. Only
    /// with [`LETTERS`], which was trained on nothing but this, and only words
    /// from [`sajilo_core::letters::to_ask`]: signs in it could end it early.
    pub fn in_english_letters(
        &self,
        patience: Duration,
        at: &Address,
        sentence: &str,
    ) -> Result<Reply, Trouble> {
        let [before, after] = WRITE_AGAIN;
        let reply = self.send(
            at,
            "/completion",
            &json!({
                "prompt": format!("{before}{sentence}{after}"),
                "n_predict": 40 + 12 * sentence.split(' ').count(),
                "temperature": 0.0,
                "top_k": 1,
                "n_probs": 1,
                "id_slot": Shown::LISTS,
                "lora": only(LETTERS),
            }),
            patience,
        )?;
        Ok(Reply {
            text: reply["content"].as_str().unwrap_or_default().to_owned(),
            pieces: reply["completion_probabilities"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|piece| {
                    let bytes = piece["bytes"].as_array()?.len();
                    Some((bytes, piece["logprob"].as_f64()?.exp()))
                })
                .collect(),
        })
    }

    /// The shortest request there is.
    pub fn touch(&self, at: &Address, shown: Shown) -> Result<(), Trouble> {
        let mut shortest = json!({ "prompt": "a", "n_predict": 1, "id_slot": shown.list() });
        if self.letters {
            shortest["lora"] = only(TRAINED);
        }
        self.tell(at, "/completion", &shortest)
    }

    fn tell(&self, at: &Address, path: &str, what: &Value) -> Result<(), Trouble> {
        self.send(at, path, what, self.patience).map(drop)
    }

    fn send(
        &self,
        at: &Address,
        path: &str,
        what: &Value,
        patience: Duration,
    ) -> Result<Value, Trouble> {
        let sent = self
            .http
            .post(format!("{}{path}", at.url))
            .bearer_auth(&at.key)
            .header("content-type", "application/json")
            .body(what.to_string())
            .send();
        let answered = async {
            let reply = sent.await?;
            let status = reply.status();
            Ok::<_, reqwest::Error>((status, reply.bytes().await?))
        };
        let (status, body) = self
            .runtime
            .block_on(async { tokio::time::timeout(patience, answered).await })
            .map_err(|_| Trouble::TooLong)?
            .map_err(|error| Trouble::Gone(error.to_string()))?;
        if status.is_success() {
            Ok(serde_json::from_slice(&body).unwrap_or_default())
        } else {
            Err(Trouble::Refused(status.to_string()))
        }
    }
}

/// With this file alone on top of the model.
fn only(top: usize) -> Value {
    json!([{ "id": top, "scale": 1.0 }])
}

/// The request, and after it each reply that named actions with what came of
/// them, as the model's training showed it.
fn told(request: &str, done: &[Step]) -> Result<Vec<Message>, String> {
    let mut told = vec![Message::user(request)];
    for (turn, step) in done.iter().enumerate() {
        let mut named = Vec::new();
        let mut results = Vec::new();
        for (at, call) in step.calls.iter().enumerate() {
            let name = ToolName::new(call.name.clone()).map_err(|error| error.to_string())?;
            let args = Value::Object(call.args.clone());
            let call = AssistantContent::tool_call(format!("{turn}.{at}"), name, args);
            if let (Some(call), Some(result)) = (call.as_tool_call(), step.results.get(at)) {
                results.push(call.result(vec![ToolResultContent::text(result.clone())]));
            }
            named.push(call);
        }
        told.push(Message::Assistant(AssistantMessage::new(named)));
        told.push(Message::tool_results(results));
    }
    Ok(told)
}

/// How likely the model found every piece of the reply it gave, together. One
/// piece it wavered over is one word of the request it wasn't sure of.
fn how_sure(reply: &Value) -> Option<f64> {
    let pieces = reply
        .pointer("/choices/0/logprobs/content")?
        .as_array()
        .filter(|pieces| !pieces.is_empty())?;
    let together: Option<f64> = pieces.iter().map(|piece| piece["logprob"].as_f64()).sum();
    together.map(f64::exp)
}

#[cfg(test)]
mod tests {
    use super::super::pretend::{self, Answer, Asked, calls, on_a_thread, word};
    use super::*;

    fn asker() -> Asker {
        Asker::new(Words::built_in().unwrap(), false, Duration::from_secs(5)).unwrap()
    }

    fn said(answer: impl Fn() -> Answer + Send + 'static) -> Result<Said, Trouble> {
        let (at, _) = on_a_thread(move |_| answer());
        asker().ask(&at, "namaste", &[], Shown::All)
    }

    fn sent(shown: Shown) -> (Asked, Value) {
        let (at, asked) = on_a_thread(|_| word("none"));
        asker()
            .ask(&at, "भोलि \"५ बजे\" \n meeting", &[], shown)
            .unwrap();
        let question = asked.lock().unwrap().remove(0);
        let body = serde_json::from_str(&question.body).unwrap();
        (question, body)
    }

    /// The model's own format is written from this by the server, so with
    /// these the same as in its training the prompt is too, to the byte.
    #[test]
    fn the_question_is_the_one_the_model_was_trained_on() {
        let (question, body) = sent(Shown::All);
        assert_eq!(question.path, "/v1/chat/completions");
        assert_eq!(question.key.as_deref(), Some("a key"));
        assert_eq!(
            body["messages"],
            json!([
                { "role": "system", "content": INSTRUCTIONS },
                { "role": "user", "content": "भोलि \"५ बजे\" \n meeting" },
            ]),
            "plain text, not a list of parts"
        );
        let tools: Vec<Value> = serde_json::from_str(TOOLS).unwrap();
        let trained: Vec<Value> = tools
            .iter()
            .map(|tool| json!({ "type": "function", "function": tool }))
            .collect();
        assert_eq!(body["tools"], Value::Array(trained));
    }

    /// What was done is told as in the training: each reply that named actions,
    /// then a result for each of them, as it was written.
    #[test]
    fn what_was_done_comes_after_the_request() {
        let call = |name: &str, args: Value| Call {
            name: name.to_owned(),
            args: args.as_object().unwrap().clone(),
        };
        let bill = |service: &str| call("get_bill", json!({ "service": service }));
        let result = r#"{"amount": "Rs 1,840", "due": "BS 2083-09-20"}"#;
        let done = [
            Step {
                calls: vec![bill("electricity"), bill("internet")],
                results: vec![result.to_owned(), "{}".to_owned()],
            },
            Step {
                calls: vec![call("add_note", json!({ "text": "दूध" }))],
                results: vec![r#"{"ok": true}"#.to_owned()],
            },
        ];
        let (at, asked) = on_a_thread(|_| word("done"));
        asker().ask(&at, "bill", &done, Shown::All).unwrap();
        let body: Value = serde_json::from_str(&asked.lock().unwrap()[0].body).unwrap();
        let named = |id: &str, name: &str, args: &str| {
            json!({
                "id": id,
                "type": "function",
                "function": { "name": name, "arguments": args },
            })
        };
        assert_eq!(
            body["messages"].as_array().unwrap()[1..],
            [
                json!({ "role": "user", "content": "bill" }),
                json!({
                    "role": "assistant",
                    "tool_calls": [
                        named("0.0", "get_bill", r#"{"service":"electricity"}"#),
                        named("0.1", "get_bill", r#"{"service":"internet"}"#),
                    ],
                }),
                json!({ "role": "tool", "tool_call_id": "0.0", "content": result }),
                json!({ "role": "tool", "tool_call_id": "0.1", "content": "{}" }),
                json!({
                    "role": "assistant",
                    "tool_calls": [named("1.0", "add_note", r#"{"text":"दूध"}"#)],
                }),
                json!({ "role": "tool", "tool_call_id": "1.0", "content": r#"{"ok": true}"# }),
            ]
        );
    }

    /// Everything sent besides. Anything new here changes how the model
    /// answers, and should be measured first.
    #[test]
    fn nothing_else_is_asked_of_the_model() {
        let (_, mut body) = sent(Shown::All);
        let body = body.as_object_mut().unwrap();
        for known in ["messages", "tools", "model"] {
            body.remove(known);
        }
        assert_eq!(
            Value::Object(body.clone()),
            json!({ "temperature": 0.0, "max_tokens": 500, "id_slot": 0 })
        );
    }

    /// Both files on top at once would be a model nobody trained.
    #[test]
    fn with_two_files_on_top_each_question_says_which_it_is_for() {
        let words = || Words::built_in().unwrap();
        let both = Asker::new(words(), true, Duration::from_secs(5)).unwrap();
        let (at, asked) = on_a_thread(|_| word("none"));
        let sent =
            |at: usize| -> Value { serde_json::from_str(&asked.lock().unwrap()[at].body).unwrap() };
        both.ask(&at, "namaste", &[], Shown::AllAndHowSure).unwrap();
        both.touch(&at, Shown::NothingSaved).unwrap();
        both.in_english_letters(Duration::from_secs(5), &at, "अफिस")
            .unwrap();
        let (trained, letters) = (
            json!([{ "id": 0, "scale": 1.0 }]),
            json!([{ "id": 1, "scale": 1.0 }]),
        );
        assert_eq!(sent(0)["lora"], trained);
        assert_eq!(sent(0)["logprobs"], true, "and what was asked before");
        assert_eq!(sent(1)["lora"], trained);
        assert_eq!(sent(2)["lora"], letters);
        assert_eq!(sent(2)["id_slot"], 2, "a place of its own");
    }

    /// One Nepali letter can be two pieces, so their bytes are what counts.
    #[test]
    fn a_sentence_in_english_letters_comes_with_how_sure_each_piece_is() {
        let (at, asked) = on_a_thread(|_| {
            let piece = |bytes: &[u8], sure: f64| json!({ "bytes": bytes, "logprob": sure.ln() });
            let reply = json!({
                "content": "office म",
                "completion_probabilities": [
                    piece(b"office", 1.0),
                    piece(&[b' ', 0xe0, 0xa4], 0.5),
                    piece(&[0xae], 1.0),
                ],
            });
            Answer::Http(200, reply.to_string())
        });
        let said = asker().in_english_letters(Duration::from_secs(5), &at, "अफिस म");
        let pieces = vec![(6, 1.0), (3, 0.5), (1, 1.0)];
        let text = "office म".to_owned();
        assert_eq!(said, Ok(Reply { text, pieces }));

        let sent: Value = serde_json::from_str(&asked.lock().unwrap()[0].body).unwrap();
        assert_eq!(
            sent["prompt"],
            "<|turn>system\nWrite the sentence again. English words in English letters, \
             everything else exactly as it is.<turn|>\n<|turn>user\nअफिस म<turn|>\n<|turn>model\n"
        );
    }

    #[test]
    fn a_shorter_list_has_a_place_of_its_own() {
        let (_, body) = sent(Shown::NothingSaved);
        assert_eq!(body["id_slot"], 1);
        let names: Vec<&str> = body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), 46);
        assert!(!names.iter().any(|name| ON_SAVED.contains(name)));
    }

    /// The same words and the same place, so nothing is read again.
    #[test]
    fn having_to_name_one_changes_nothing_else() {
        let (_, all) = sent(Shown::All);
        let (_, mut must) = sent(Shown::AllAndOneIsRight);
        let choice = must.as_object_mut().unwrap().remove("tool_choice");
        assert_eq!(choice, Some(json!("required")));
        assert_eq!(must, all);
    }

    #[test]
    fn asking_how_sure_it_is_changes_nothing_else() {
        let (_, all) = sent(Shown::All);
        let (_, mut sure) = sent(Shown::AllAndHowSure);
        let sure_too = sure.as_object_mut().unwrap();
        assert_eq!(sure_too.remove("logprobs"), Some(json!(true)));
        assert_eq!(sure_too.remove("top_logprobs"), Some(json!(1)));
        assert_eq!(sure, all);
    }

    #[test]
    fn it_is_as_sure_as_all_the_pieces_together() {
        let ask = |logprobs: Value| {
            let (at, _) = on_a_thread(move |_| pretend::sure("none", &logprobs));
            asker()
                .ask(&at, "namaste", &[], Shown::AllAndHowSure)
                .unwrap()
                .sure
        };
        let half = json!({ "token": "a", "logprob": 0.5_f64.ln() });
        let sure = ask(json!({ "content": [half, half] })).unwrap();
        assert!((sure - 0.25).abs() < 1e-9, "{sure}");
        // Not known is never taken for sure.
        for unknown in [
            json!(null),
            json!({ "content": [] }),
            json!({ "content": [half, {}] }),
        ] {
            assert_eq!(ask(unknown), None);
        }
    }

    /// Changed on purpose, with a model that knows the new words? Then change
    /// these too. Otherwise put the files back; see their README.
    #[test]
    fn the_words_are_the_ones_of_the_training() {
        let mark = |text: &str| {
            text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |mark, byte| {
                (mark ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            })
        };
        assert_eq!(mark(INSTRUCTIONS), 0xc49d_e1b7_8c19_621a);
        assert_eq!(mark(TOOLS), 0xcf4c_1b7a_a720_eb9d);
    }

    #[test]
    fn it_hands_over_what_the_model_named() {
        let named = said(|| {
            calls(&[
                ("world_time", json!({ "city": "Doha" })),
                ("water_today", json!({})),
            ])
        })
        .unwrap();
        let names: Vec<_> = named.calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(names, ["world_time", "water_today"]);
        assert_eq!(named.calls[0].args["city"], "Doha");
        assert_eq!(said(|| word(" several\n")).unwrap().word, "several");
    }

    /// A question long after the last one finds the line it used closed. That
    /// is not the server going away, which would get it stopped and started.
    #[test]
    fn a_pause_between_questions_is_no_trouble() {
        let idle = Duration::from_millis(60);
        let at = pretend::that_hangs_up_after(idle, || word("none"));
        let asker = asker();
        for turn in 0..5 {
            let said = asker.ask(&at, "namaste", &[], Shown::All);
            assert_eq!(said.map(|said| said.word), Ok("none".into()), "{turn}");
            std::thread::sleep(idle * 3);
        }
    }

    /// The model writes this text itself, so it can be anything at all. None
    /// of it may come through as half of an action.
    #[test]
    fn a_broken_reply_names_nothing() {
        let call = |arguments: Value| {
            json!({
                "role": "assistant",
                "content": "",
                "tool_calls": [{
                    "id": "1",
                    "type": "function",
                    "function": { "name": "add_plan", "arguments": arguments },
                }],
            })
        };
        let broken = [
            // Cut short: half of the title.
            ("length", call(json!("{\"title\": \"Call moth"))),
            ("tool_calls", call(json!("{\"title\": \"Call moth"))),
            ("length", call(json!("{\"title\": \"Call mother\"}"))),
            ("tool_calls", call(json!("title: Call"))),
            ("tool_calls", call(json!("[1, 2]"))),
            ("tool_calls", call(json!("null"))),
            ("tool_calls", call(json!(7))),
            ("stop", json!({ "role": "assistant", "content": null })),
            ("stop", json!({ "role": "assistant" })),
        ];
        for (finish, message) in broken {
            let shown = message.to_string();
            let reply = said(move || pretend::reply(finish, message.clone()));
            let named = reply.map_or(0, |said| {
                said.calls
                    .iter()
                    .filter(|call| call.args.contains_key("title"))
                    .count()
            });
            assert_eq!(named, 0, "{finish} {shown}");
        }
    }

    #[test]
    fn what_is_no_reply_is_an_error() {
        for (status, body) in [
            (200, ""),
            (200, "<html>"),
            (200, "{}"),
            (200, "{\"choices\": []}"),
            (500, "{\"error\": {\"message\": \"Failed to parse input\"}}"),
            (401, "{}"),
            (302, ""),
        ] {
            let got = said(move || Answer::Http(status, body.to_owned()));
            assert!(
                matches!(got, Err(Trouble::Refused(_))),
                "{status} {body}: {got:?}"
            );
        }
    }

    #[test]
    fn it_tells_a_server_that_went_away_from_one_that_hangs() {
        assert!(matches!(said(|| Answer::HangUp), Err(Trouble::Gone(_))));
        let nobody = Address {
            url: "http://127.0.0.1:9".to_owned(),
            key: String::new(),
        };
        assert!(matches!(
            asker().ask(&nobody, "namaste", &[], Shown::All),
            Err(Trouble::Gone(_))
        ));
        let (at, _) = on_a_thread(|_| Answer::Hang);
        let hurried = Asker::new(
            Words::built_in().unwrap(),
            false,
            Duration::from_millis(200),
        )
        .unwrap();
        assert_eq!(
            hurried.ask(&at, "namaste", &[], Shown::All),
            Err(Trouble::TooLong)
        );
    }
}
