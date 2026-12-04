use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::AgentRun;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    InProgress,
    Done,
}

#[model]
pub struct RunTask {
    pub id: i64,
    pub run_id: i64,
    pub title: String,
    #[default]
    pub status: TaskStatus,
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub run: BelongsTo<AgentRun>,
}

#[factory(RunTask)]
pub struct RunTaskFactory;

impl RunTaskFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RunTask> {
        create!(RunTask {
            run: AgentRun::factory(),
            title: fake.sentence(),
            position: 0,
        })
    }
}
