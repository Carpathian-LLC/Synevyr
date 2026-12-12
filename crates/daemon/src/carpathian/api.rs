//! The Synevyr API at `{issuer}/synevyr/v1`: the levels Carpathian offers, the person's
//! entitlements, and applications.

use serde::{Deserialize, Serialize};
use synevyr_protocol::methods::{AccountInfo, ApplyParams};

use super::{Carpathian, CarpathianError, REQUEST_LIMIT, json_of};
use crate::access::{Decision, Ladder, Level};
use crate::secrets::Secret;

/// `GET /levels`.
#[derive(Deserialize)]
struct Levels {
    levels: Vec<Level>,
}

/// `GET /entitlements`: who's signed in, and their latest application for each level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entitlements {
    /// The account's name and email.
    pub account: AccountInfo,
    /// One decision per level the person applied for.
    #[serde(default)]
    pub levels: Vec<Decision>,
}

impl Carpathian {
    /// The levels Carpathian offers, as a ladder.
    ///
    /// # Errors
    ///
    /// Fails when Carpathian can't be reached, or its levels break a rule of the ladder.
    pub async fn levels(&self) -> Result<Ladder, CarpathianError> {
        let request = self.http.get(self.issuer.api("levels")).timeout(REQUEST_LIMIT);
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        let Levels { levels } = json_of(response).await?;
        Ladder::checked(levels).map_err(CarpathianError::Unexpected)
    }

    /// The signed-in person's account and entitlements.
    ///
    /// # Errors
    ///
    /// Fails with [`CarpathianError::Unauthorized`] when `access` is expired or revoked, or
    /// when Carpathian can't be reached.
    pub async fn entitlements(&self, access: &Secret) -> Result<Entitlements, CarpathianError> {
        let request = self.http.get(self.issuer.api("entitlements"));
        let request = request.bearer_auth(access.expose()).timeout(REQUEST_LIMIT);
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        json_of(response).await
    }

    /// Sends `application`, exactly as given, and returns where it stands.
    ///
    /// # Errors
    ///
    /// Fails as [`Self::entitlements`] does, or with Carpathian's refusal.
    pub async fn apply(
        &self,
        access: &Secret,
        application: &ApplyParams,
    ) -> Result<Decision, CarpathianError> {
        let request = self.http.post(self.issuer.api("applications")).json(application);
        let request = request.bearer_auth(access.expose()).timeout(REQUEST_LIMIT);
        let response = request.send().await.map_err(CarpathianError::from_http)?;
        json_of(response).await
    }
}
