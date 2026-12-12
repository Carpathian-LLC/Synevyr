//! `playbook.copy` and `playbook.update`: how a playbook moves between the Playbook Library and
//! a workspace, and how a copy catches up with the Library playbook it came from.

use serde_json::Value;
use synevyr_protocol::methods::{self, CopyPlaybookParams, PlaybookSpec, UpdatePlaybookParams};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};
use crate::playbooks::{Keeper, Saving, editable, stored, usable};
use crate::state::Placement;

/// Copies a playbook the person may use into a workspace, or into the Playbook Library when no
/// workspace is named, under the name `as` holds. The copy is the person's own to change, even
/// when Carpathian sent the playbook it came from. A copy in a workspace of a Library playbook
/// follows that one, and so does a workspace playbook copied into the Library, so the list
/// shows when the Library playbook has changed since.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` or `CARPATHIAN_UNREACHABLE` at `/name` as
/// [`usable`] does, `INVALID_PARAMS` at `/as` when the new name isn't one,
/// `WORKSPACE_NOT_FOUND` at `/workspace`, `PLAYBOOK_EXISTS` at `/as` when another playbook
/// holds the new name, and `TOOL_NOT_FOUND` or `SKILL_NOT_FOUND` when something the playbook
/// uses is gone. A refused copy changes nothing.
pub async fn copy(call: &Call, params: CopyPlaybookParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let source = usable(shared, "/name", &params.name).await?;
    let name = crate::names::named(&params.copy, "The copy")
        .map_err(|why| RpcError::invalid_field("/as", why))?;
    if let Some(id) = params.workspace {
        crate::workspace_admin::known(&shared.store, id).await?;
    }
    let copy_of = Some(source.playbook.name.clone());
    let kept = source.playbook.preauthorized.clone();
    let spec = PlaybookSpec { name, ..source.playbook };
    let placement = Placement { workspace: params.workspace, over_hidden: false, copy_of };
    let saving = Saving { spec, replaces: None, kept, placement, named_at: "/as" };
    result(methods::PLAYBOOK_COPY, &stored(Keeper::of(shared), saving).await?)
}

/// Brings a workspace playbook up to date with the Library playbook it's a copy of: the copy
/// takes that playbook's content and keeps its own name and workspace.
///
/// # Errors
///
/// Fails at `/name` with `PLAYBOOK_NOT_FOUND` when there's no such playbook, when it isn't a
/// copy of a Library playbook, or when the person may no longer use that one, with
/// `READ_ONLY` when Carpathian sent it, `CARPATHIAN_UNREACHABLE` when a level can't be
/// confirmed, and `TOOL_NOT_FOUND` or `SKILL_NOT_FOUND` when something the Library playbook
/// uses is gone. A refused update changes nothing.
pub async fn update(call: &Call, params: UpdatePlaybookParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let copy = editable(shared, "/name", &params.name).await?;
    let name = copy.playbook.name;
    let Some(source) = copy.copied_from else {
        let why = format!(
            "{name} isn't a copy of a playbook in the Playbook Library, so there's nothing to \
             update it from."
        );
        return Err(RpcError::with_field(ErrorCode::PLAYBOOK_NOT_FOUND, "/name", why));
    };
    let library = usable(shared, "/name", &source).await?;
    let kept = library.playbook.preauthorized.clone();
    let spec = PlaybookSpec { name: name.clone(), ..library.playbook };
    let placement = Placement { workspace: None, over_hidden: false, copy_of: Some(source) };
    let saving = Saving { spec, replaces: Some(name), kept, placement, named_at: "/name" };
    result(methods::PLAYBOOK_UPDATE, &stored(Keeper::of(shared), saving).await?)
}
