//! Preserve the session-local single instance and command protocol used by 3.x.
use crate::store::wide;
use anyhow::Result;
use std::{io, ptr::null};
use windows_sys::Win32::{Foundation::*, System::Threading::*};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Handle {
    fn new(name: &str, mutex: bool) -> Result<Self> {
        let key = wide(format!(r"Local\TideDock.{name}.1"));
        let h = unsafe {
            if mutex {
                CreateMutexW(null(), 0, key.as_ptr())
            } else {
                CreateEventW(null(), 0, 0, key.as_ptr())
            }
        };
        if h.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        Ok(Self(h))
    }
    fn signaled(&self) -> Result<bool> {
        match unsafe { WaitForSingleObject(self.0, 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(io::Error::last_os_error().into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Quit,
    Toggle,
    Show,
}

pub struct Instance {
    mutex: Handle,
    events: [Handle; 3],
    owner: bool,
}
impl Instance {
    pub fn claim(command: Command) -> Result<Option<Self>> {
        let mut this = Self {
            mutex: Handle::new("Active", true)?,
            events: [
                Handle::new("Quit", false)?,
                Handle::new("ToggleColors", false)?,
                Handle::new("Pop", false)?,
            ],
            owner: false,
        };
        this.owner = this.mutex.signaled()?;
        if this.owner {
            return Ok(Some(this));
        }
        if unsafe { SetEvent(this.events[command as usize].0) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(None)
    }
    pub fn receive(&self) -> Result<Option<Command>> {
        for cmd in [Command::Quit, Command::Toggle, Command::Show] {
            if self.events[cmd as usize].signaled()? {
                return Ok(Some(cmd));
            }
        }
        Ok(None)
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        if self.owner {
            unsafe {
                ReleaseMutex(self.mutex.0);
            }
        }
    }
}
