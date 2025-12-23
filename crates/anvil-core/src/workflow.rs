use serde::Deserialize;
use anvil_tools::tools::Tool;

#[derive(Debug, Deserialize)]
pub struct Workflow<'a> {
    pub name: &'a str,

    #[serde(borrow)]
    pub tools: Vec<Tool<'a>>,
}
