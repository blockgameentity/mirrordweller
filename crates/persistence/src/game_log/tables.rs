use crate::database::DatabaseService;
use crate::Error;

pub fn ensure_game_log_tables(db: &DatabaseService) -> Result<(), Error> {
    db.store()?;
    Ok(())
}
