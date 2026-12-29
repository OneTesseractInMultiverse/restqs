//! Typed rejection checks shared by the database conformance suites.

use std::error::Error;

/// Extract a policy error for comparison. Successful queries yield no rejection, while setup,
/// driver and other unexpected errors propagate unchanged to the test runner.
pub(super) fn policy_error<E: Error + 'static, T>(
    result: Result<T, Box<dyn Error>>,
) -> Result<Option<E>, Box<dyn Error>> {
    match result {
        Ok(_) => Ok(None),
        Err(error) => Ok(Some(*error.downcast::<E>()?)),
    }
}

#[cfg(test)]
mod tests {
    //! Exercise the test boundary without reading environment variables or opening a database.

    use super::{Error, policy_error};
    use restqs::RqsError;
    use std::env::VarError;

    #[test]
    fn missing_database_url_propagates_the_setup_error() {
        let result = policy_error::<RqsError, ()>(Err(VarError::NotPresent.into()));
        assert_eq!(
            result
                .err()
                .as_deref()
                .and_then(|error| error.downcast_ref::<VarError>()),
            Some(&VarError::NotPresent)
        );
    }

    #[test]
    fn successful_query_has_no_policy_error() -> Result<(), Box<dyn Error>> {
        assert_eq!(policy_error::<RqsError, _>(Ok(()))?, None);
        Ok(())
    }
}
