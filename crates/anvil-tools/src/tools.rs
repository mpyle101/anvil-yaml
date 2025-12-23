use std::collections::HashMap;

use serde::Deserialize;

use crate::port::{Port, Direction, Cardinality};

pub type Outputs<'a> = Vec<OutputSpec<'a>>;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum Tool<'a> {
    #[serde(rename = "input", borrow)]
    Input(InputTool<'a>),

    #[serde(rename = "filter", borrow)]
    Filter(FilterTool<'a>),

    #[serde(rename = "join", borrow)]
    Join(JoinTool<'a>),

    #[serde(rename = "output", borrow)]
    Output(OutputTool<'a>),
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum OutputTarget {
    Tool(u32),
    ToolPort(String), // "3:left"
}

impl<'a> Tool<'a> {
    pub fn id(&self) -> u32
    {
        match self {
            Tool::Input(t) => t.id,
            Tool::Filter(t) => t.id,
            Tool::Join(t) => t.id,
            Tool::Output(t) => t.id,
        }
    }

    pub fn name(&self) -> &str
    {
        match self {
            Tool::Input(t) => t.name,
            Tool::Filter(t) => t.name,
            Tool::Join(t) => t.name,
            Tool::Output(t) => t.name,
        }
    }

    pub fn enabled(&self) -> bool
    {
        match self {
            Tool::Input(t) => t.enabled,
            Tool::Filter(t) => t.enabled,
            Tool::Join(t) => t.enabled,
            Tool::Output(t) => t.enabled,
        }
    }

    pub fn outputs(&self) -> &Outputs<'_>
    {
        match self {
            Tool::Input(t) => &t.outputs,
            Tool::Filter(t) => &t.outputs,
            Tool::Join(t) => &t.outputs,
            Tool::Output(t) => &t.outputs,
        }
    }

    pub fn ports(&self) -> &'static [Port]
    {
        match self {
            Tool::Input(_) => &[
                Port {
                    name: "out",
                    direction: Direction::Output,
                    cardinality: Cardinality::Multiple,
                    required: true,
                },
            ],

            Tool::Filter(_) => &[
                Port {
                    name: "in",
                    direction: Direction::Input,
                    cardinality: Cardinality::Single,
                    required: true,
                },
                Port {
                    name: "true",
                    direction: Direction::Output,
                    cardinality: Cardinality::Multiple,
                    required: true,
                },
                Port {
                    name: "false",
                    direction: Direction::Output,
                    cardinality: Cardinality::Multiple,
                    required: false,
                },
            ],

            Tool::Join(_) => &[
                Port {
                    name: "left",
                    direction: Direction::Input,
                    cardinality: Cardinality::Single,
                    required: true,
                },
                Port {
                    name: "right",
                    direction: Direction::Input,
                    cardinality: Cardinality::Single,
                    required: true,
                },
                Port {
                    name: "joined",
                    direction: Direction::Output,
                    cardinality: Cardinality::Multiple,
                    required: false,
                },
                Port {
                    name: "left",
                    direction: Direction::Output,
                    cardinality: Cardinality::Multiple,
                    required: false,
                },
                Port {
                    name: "right",
                    direction: Direction::Output,
                    cardinality: Cardinality::Multiple,
                    required: false,
                },
            ],

            Tool::Output(_) => &[
                Port {
                    name: "in",
                    direction: Direction::Input,
                    cardinality: Cardinality::Single,
                    required: true,
                },
            ],
        }
    }

    pub fn default_input_port(&self) -> Option<&'static str>
    {
        match self {
            Tool::Join(_) => None,
            _ => self
                .ports()
                .iter()
                .find(|p| p.direction == Direction::Input)
                .map(|p| p.name),
        }
    }

    pub fn default_output_port(&self) -> Option<&'static str>
    {
        self.ports()
            .iter()
            .find(|p| p.direction == Direction::Output)
            .map(|p| p.name)
    }
}

#[derive(Debug)]
pub struct ToolPorts {
    pub inputs: Vec<&'static str>,
    pub outputs: Vec<&'static str>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutputSpec<'a> {
    pub name: &'a str,
    pub port: &'a str, // "3:left" or "4"
}

/* --- Tool Config Structs --- */

fn filter_default() -> &'static str { "Filter" }
fn join_default() -> &'static str { "Join" }
fn input_default() -> &'static str { "Input" }
fn output_default() -> &'static str { "Output" }
fn enabled_default() -> bool { true }

#[derive(Debug, Clone, Deserialize)]
pub struct InputTool<'a> {
    pub id: u32,
    pub format: &'a str,
    pub uri: &'a str,

    #[serde(default = "enabled_default")]
    pub enabled: bool,

    #[serde(default = "input_default")]
    pub name: &'a str,

    #[serde(default)]
    pub outputs: Outputs<'a>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FilterTool<'a> {
    pub id: u32,
    pub predicate: &'a str,

    #[serde(default = "enabled_default")]
    pub enabled: bool,

    #[serde(default = "filter_default")]
    pub name: &'a str,

    #[serde(default)]
    pub outputs: Outputs<'a>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JoinTool<'a> {
    pub id: u32,
    pub join_type: &'a str,
    pub on: Vec<HashMap<String, String>>,

    #[serde(default = "enabled_default")]
    pub enabled: bool,

    #[serde(default = "join_default")]
    pub name: &'a str,

    #[serde(default)]
    pub outputs: Outputs<'a>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutputTool<'a> {
    pub id: u32,
    pub format: &'a str,
    pub uri: &'a str,
    pub streaming: Option<bool>,

    #[serde(default = "enabled_default")]
    pub enabled: bool,

    #[serde(default = "output_default")]
    pub name: &'a str,

    #[serde(default)]
    pub outputs: Outputs<'a>,
}
