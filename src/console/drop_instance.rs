use laravel::console::{Console, command};

use crate::instance;

/// Delete the database of an instance (not its root directory)...
#[command("jar:drop")]
async fn drop_instance(
    console: &mut Console,
    /// Name of the instance, as given to `jar:start --instance`.
    #[arg(long)]
    instance: String,
    /// Really delete. Without it the command only says what it would do.
    #[arg(long)]
    yes: bool,
) -> laravel::Result<()> {
    instance::validate_name(&instance).map_err(laravel::Error::msg)?;
    let database = instance::database_name(&instance);
    if !yes {
        console.line(format!(
            "Would drop the database {database}. Its root directory stays. Run again with --yes to do it."
        ));
        return Ok(());
    }
    let base = std::env::var("DATABASE_URL")
        .map_err(|_| laravel::Error::msg("DATABASE_URL is not set; it names the Postgres server"))?;
    let url = instance::with_database(&base, &database).map_err(laravel::Error::msg)?;
    if instance::drop_database(&url).await.map_err(laravel::Error::msg)? {
        console.line(format!("Dropped the database {database}."));
    } else {
        console.line(format!("No database {database}. Nothing to do."));
    }
    Ok(())
}
