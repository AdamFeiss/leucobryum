use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::AgentRun;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Question,
    Permission,
}

#[model]
pub struct InputRequest {
    pub id: i64,
    pub run_id: i64,
    pub kind: InputKind,
    pub question: String,
    pub options: Option<serde_json::Value>,
    pub answer: Option<String>,
    pub answered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub run: BelongsTo<AgentRun>,
}

#[factory(InputRequest)]
pub struct InputRequestFactory;

impl InputRequestFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<InputRequest> {
        create!(InputRequest {
            run: AgentRun::factory(),
            kind: InputKind::Question,
            question: fake.sentence(),
        })
    }
}
