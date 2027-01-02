//! 设备管理：通过 core Identity/Contacts 执行列表、备注改名、删除、发送租约。
//! 设备密钥永远不进入前端（Contact 快照不含秘密）。

use hermod_core::contacts::Contact;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    /// pending | active
    pub state: String,
}

impl From<&Contact> for DeviceInfo {
    fn from(contact: &Contact) -> Self {
        Self {
            id: contact.device_id.to_string(),
            name: contact.name.clone(),
            created_at: contact.created_at,
            updated_at: contact.updated_at,
            state: match contact.state {
                hermod_core::contacts::PairingState::Legacy => "legacy".into(),
                hermod_core::contacts::PairingState::Pending => "pending".into(),
                hermod_core::contacts::PairingState::Active => "active".into(),
            },
        }
    }
}

/// 列表（含 pending 摘要，不含秘密）。
pub fn list(contacts: &hermod_core::contacts::Contacts) -> Result<Vec<DeviceInfo>, String> {
    Ok(contacts
        .list()
        .map_err(|e| e.to_string())?
        .iter()
        .map(DeviceInfo::from)
        .collect())
}

pub fn rename(
    contacts: &hermod_core::contacts::Contacts,
    id: &str,
    name: &str,
) -> Result<(), String> {
    let device_id: hermod_core::identity::DeviceId =
        id.parse().map_err(|e| format!("invalid device id: {e}"))?;
    contacts
        .rename(device_id, name)
        .map_err(|e| format!("rename: {e}"))
}

pub fn remove(contacts: &hermod_core::contacts::Contacts, id: &str) -> Result<bool, String> {
    let device_id: hermod_core::identity::DeviceId =
        id.parse().map_err(|e| format!("invalid device id: {e}"))?;
    let existed = contacts.find_any(device_id).map_err(|e| e.to_string())?;
    if existed.is_none() {
        return Ok(false);
    }
    contacts
        .remove(device_id)
        .map(|_| true)
        .map_err(|e| format!("remove: {e}"))
}
