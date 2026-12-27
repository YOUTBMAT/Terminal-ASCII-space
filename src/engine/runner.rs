use std::{
    io::{self, Write},
    panic,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use super::{
    pty_shell::PtyShell, reactivity::Reactivity, renderer::Renderer, Canvas, Rgb, Theme,
    ThemeAction,
};
use crate::themes;
use crossterm::{
    cursor::{Hide, SetCursorStyle, Show},
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    style::{Attribute, Print, SetAttribute},
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
const UNFOCUSED_FRAME_TIME: Duration = Duration::from_millis(200);
const CHILD_POLL_TIME: Duration = Duration::from_millis(100);
const TERMINAL_CHECK_INTERVAL: Duration = Duration::from_millis(250);
const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_FPS: u16 = 120;
const MOUSE_SCROLL_LINES: i32 = 3;

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(error) = execute!(
            stdout,
            EnterAlternateScreen,
            Print("\x1b[?1000h\x1b[?1002h\x1b[?1006h"),
            EnableBracketedPaste,
            Print("\x1b[?1004h"),
            Hide
        ) {
            let _ = execute!(
                stdout,
                Print("\x1b[?1004l"),
                Print("\x1b[?1006l\x1b[?1002l\x1b[?1000l"),
                DisableBracketedPaste,
                LeaveAlternateScreen
            );
            let _ = terminal::disable_raw_mode();
            return Err(error);
        }
        ACTIVE.store(true, Ordering::SeqCst);
        Ok(Self)
    }

    fn restore() {
        if ACTIVE.swap(false, Ordering::SeqCst) {
            let mut stdout = io::stdout();
            let _ = execute!(
                stdout,
                Show,
                SetCursorStyle::DefaultUserShape,
                SetAttribute(Attribute::Reset),
                Print("\x1b[?1004l"),
                Print("\x1b[?1006l\x1b[?1002l\x1b[?1000l"),
                DisableBracketedPaste,
                LeaveAlternateScreen
            );
            let _ = terminal::disable_raw_mode();
            let _ = stdout.flush();
        }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        Self::restore();
    }
}

struct TerminalWatchdog {
    stop: Arc<AtomicBool>,
    error: Arc<Mutex<Option<io::Error>>>,
    thread: Option<JoinHandle<()>>,
}

impl TerminalWatchdog {
    fn start(terminate: Arc<AtomicBool>) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let error = Arc::new(Mutex::new(None));
        let thread_stop = Arc::clone(&stop);
        let thread_error = Arc::clone(&error);
        let thread = thread::Builder::new()
            .name("terminal-watchdog".to_string())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    match terminal_connection_check() {
                        Ok(()) => {}
                        Err(error) if is_terminal_disconnect(&error) => {
                            terminate.store(true, Ordering::Relaxed);
                            break;
                        }
                        Err(error) => {
                            *thread_error
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(error);
                            terminate.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                    thread::park_timeout(TERMINAL_CHECK_INTERVAL);
                }
            })?;
        Ok(Self {
            stop,
            error,
            thread: Some(thread),
        })
    }

    fn shutdown(&mut self) -> io::Result<()> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            if thread.join().is_err() {
                return Err(io::Error::other("terminal watchdog thread panicked"));
            }
        }
        match self
            .error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

struct TerminalEventReader {
    stop: Arc<AtomicBool>,
    events: Receiver<io::Result<Event>>,
    thread: Option<JoinHandle<()>>,
}

impl TerminalEventReader {
    fn start() -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let (sender, events) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("terminal-events".to_string())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    match event::poll(EVENT_POLL_INTERVAL) {
                        Ok(true) => match event::read() {
                            Ok(event) => {
                                if sender.send(Ok(event)).is_err() {
                                    break;
                                }
                            }
                            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                            Err(error) => {
                                let _ = sender.send(Err(error));
                                break;
                            }
                        },
                        Ok(false) => {}
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                        Err(error) => {
                            let _ = sender.send(Err(error));
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            stop,
            events,
            thread: Some(thread),
        })
    }

    fn recv_timeout(&self, timeout: Duration) -> Result<Option<Event>, io::Error> {
        match self.events.recv_timeout(timeout) {
            Ok(Ok(event)) => Ok(Some(event)),
            Ok(Err(error)) => Err(error),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(io::Error::other(
                "terminal event reader stopped unexpectedly",
            )),
        }
    }

    fn shutdown(&mut self, detach: bool) -> io::Result<()> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            if detach {
                drop(thread);
            } else if thread.join().is_err() {
                return Err(io::Error::other("terminal event reader thread panicked"));
            }
        }
        Ok(())
    }
}

impl Drop for TerminalEventReader {
    fn drop(&mut self) {
        if let Err(error) = self.shutdown(true) {
            eprintln!("Terminal event reader failed: {error}");
        }
    }
}

impl Drop for TerminalWatchdog {
    fn drop(&mut self) {
        if let Err(error) = self.shutdown() {
            eprintln!("Terminal watchdog failed: {error}");
        }
    }
}

pub(super) fn run(mut theme: Box<dyn Theme>, fps: u16) -> Result<(), Box<dyn std::error::Error>> {
    if !(1..=MAX_FPS).contains(&fps) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("FPS must be between 1 and {MAX_FPS}"),
        )
        .into());
    }
    panic::set_hook(Box::new(|info| {
        TerminalGuard::restore();
        eprintln!("space-terminal panic: {info}");
    }));

    let terminate = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&terminate))?;
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&terminate))?;
    #[cfg(unix)]
    signal_hook::flag::register(signal_hook::consts::SIGHUP, Arc::clone(&terminate))?;

    terminal_connection_check()?;
    let size = terminal::size()?;
    theme.resize(size.0, size.1);
    let mut shell = PtyShell::spawn(size.0, size.1)?;
    let mut terminal_grid = shell.grid();
    let _terminal_guard = TerminalGuard::enter()?;
    let mut renderer = Renderer::new(size.0, size.1);
    let mut canvas = Canvas::new(size.0, size.1);
    let mut reactivity = Reactivity::start();
    let mut event_reader = TerminalEventReader::start()?;
    let mut terminal_watchdog = TerminalWatchdog::start(Arc::clone(&terminate))?;
    let mut last_frame = Instant::now();
    let mut focused = true;
    let mut paused = false;
    let mut scene_dirty = false;
    let mut status_notice: Option<(String, Rgb, Instant)> = None;
    let mut last_output_bytes = 0_u64;
    let mut terminal_dirty = false;
    let mut selection_anchor = None;
    let mut selection = None;
    let mut picker_open = false;
    let mut picker_selection = themes::index_of(theme.id());
    let mut burst_until = Instant::now();
    let mut next_child_poll = Instant::now();

    loop {
        if terminate.load(Ordering::Relaxed) {
            break;
        }
        let loop_now = Instant::now();
        if loop_now >= next_child_poll {
            if shell.child_exited()? {
                break;
            }
            next_child_poll = loop_now + CHILD_POLL_TIME;
        }

        observe_output(
            &shell,
            &mut last_output_bytes,
            &mut burst_until,
            &mut terminal_dirty,
            loop_now,
        );
        expire_notice(
            &mut status_notice,
            &mut scene_dirty,
            &mut renderer,
            loop_now,
        );

        let until_frame = if scene_dirty || terminal_dirty {
            Duration::ZERO
        } else {
            frame_interval(paused, focused, fps)
                .map(|interval| interval.saturating_sub(loop_now.duration_since(last_frame)))
                .unwrap_or(CHILD_POLL_TIME)
        };
        let timeout = until_frame.min(next_child_poll.saturating_duration_since(loop_now));
        let event = match event_reader.recv_timeout(timeout) {
            Ok(event) => event,
            Err(_) if terminate.load(Ordering::Relaxed) => break,
            Err(error) if is_terminal_disconnect(&error) => {
                terminate.store(true, Ordering::Relaxed);
                break;
            }
            Err(error) => return Err(error.into()),
        };
        if terminate.load(Ordering::Relaxed) {
            break;
        }
        if let Some(event) = event {
            match event {
                Event::Key(key) if key.kind != crossterm::event::KeyEventKind::Release => {
                    if key.code == KeyCode::F(10) {
                        break;
                    }
                    if is_copy_selection_key(key)
                        && terminal_grid.mouse_mode == vt100::MouseProtocolMode::None
                    {
                        if let Some(selection) = selection {
                            copy_selection_to_terminal(&terminal_grid, selection)?;
                            continue;
                        }
                    }
                    if let Some(delta) = scrollback_delta(key, &terminal_grid) {
                        if shell.scrollback_by(delta) {
                            shell.copy_grid_into(&mut terminal_grid);
                            renderer.terminal_changed();
                            terminal_dirty = false;
                            scene_dirty = true;
                        }
                        continue;
                    }
                    if is_alt_char(key, 't') {
                        let next_id = themes::next_id(theme.id());
                        let (name, preference_error) = activate_theme(
                            &mut theme,
                            next_id,
                            size_for(&terminal_grid),
                            &mut canvas,
                            &mut renderer,
                        )?;
                        status_notice = Some((
                            theme_notice(name, preference_error),
                            Rgb(92, 207, 220),
                            Instant::now() + Duration::from_secs(2),
                        ));
                        picker_open = false;
                        scene_dirty = true;
                        reactivity.note_input();
                        continue;
                    }
                    if is_alt_char(key, 'm') {
                        picker_open = !picker_open;
                        picker_selection = themes::index_of(theme.id());
                        scene_dirty = true;
                        renderer.force_redraw();
                        reactivity.note_input();
                        continue;
                    }
                    if picker_open {
                        match key.code {
                            KeyCode::Up => {
                                picker_selection = if picker_selection == 0 {
                                    themes::available().len() - 1
                                } else {
                                    picker_selection - 1
                                };
                                scene_dirty = true;
                                renderer.force_redraw();
                                continue;
                            }
                            KeyCode::Down => {
                                picker_selection =
                                    (picker_selection + 1) % themes::available().len();
                                scene_dirty = true;
                                renderer.force_redraw();
                                continue;
                            }
                            KeyCode::Enter => {
                                let selected = themes::available()[picker_selection];
                                let (name, preference_error) = activate_theme(
                                    &mut theme,
                                    selected.id,
                                    size_for(&terminal_grid),
                                    &mut canvas,
                                    &mut renderer,
                                )?;
                                status_notice = Some((
                                    theme_notice(name, preference_error),
                                    Rgb(92, 207, 220),
                                    Instant::now() + Duration::from_secs(2),
                                ));
                                picker_open = false;
                                scene_dirty = true;
                                reactivity.note_input();
                                continue;
                            }
                            KeyCode::Esc => {
                                picker_open = false;
                                scene_dirty = true;
                                renderer.force_redraw();
                                continue;
                            }
                            _ => {
                                picker_open = false;
                                scene_dirty = true;
                                renderer.force_redraw();
                                continue;
                            }
                        }
                    }
                    if key.code == KeyCode::F(9) {
                        theme.action(ThemeAction::ToggleFeature("warp-drive"));
                        scene_dirty = true;
                        renderer.force_redraw();
                        continue;
                    }
                    if key.code == KeyCode::F(5) {
                        status_notice = theme
                            .action(ThemeAction::ToggleFeature("solar-system"))
                            .map(|notice| {
                                (
                                    notice.text,
                                    notice.accent,
                                    Instant::now() + Duration::from_secs(2),
                                )
                            });
                        scene_dirty = true;
                        renderer.force_redraw();
                        continue;
                    }
                    if key.code == KeyCode::F(4)
                        || (key.code == KeyCode::Char('p')
                            && key
                                .modifiers
                                .contains(KeyModifiers::CONTROL | KeyModifiers::ALT))
                    {
                        status_notice = theme.action(ThemeAction::CyclePalette).map(|notice| {
                            (
                                notice.text,
                                notice.accent,
                                Instant::now() + Duration::from_secs(2),
                            )
                        });
                        scene_dirty = true;
                        renderer.force_redraw();
                        continue;
                    }
                    if key.code == KeyCode::F(12)
                        || (key.code == KeyCode::Char('s')
                            && key
                                .modifiers
                                .contains(KeyModifiers::CONTROL | KeyModifiers::ALT))
                    {
                        paused = !paused;
                        scene_dirty = true;
                        renderer.force_redraw();
                        continue;
                    }
                    reactivity.note_input();
                    shell.write_input(&encode_key(key, terminal_grid.application_cursor)?)?;
                    observe_output(
                        &shell,
                        &mut last_output_bytes,
                        &mut burst_until,
                        &mut terminal_dirty,
                        Instant::now(),
                    );
                    scene_dirty = true;
                }
                Event::Resize(width, height) => {
                    shell.resize(width, height)?;
                    shell.copy_grid_into(&mut terminal_grid);
                    theme.resize(width, height);
                    canvas.resize(width, height);
                    renderer.resize(width, height);
                    selection_anchor = None;
                    selection = None;
                    renderer.set_selection(None);
                    scene_dirty = true;
                }
                Event::Paste(text) => {
                    shell.write_paste(&text, terminal_grid.bracketed_paste)?;
                }
                Event::Mouse(mouse) => {
                    if terminal_grid.mouse_mode != vt100::MouseProtocolMode::None {
                        shell.write_mouse(mouse)?;
                        selection_anchor = None;
                        selection = None;
                        renderer.set_selection(None);
                        scene_dirty = true;
                    } else {
                        match mouse.kind {
                            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                                let delta = if mouse.kind == MouseEventKind::ScrollUp {
                                    MOUSE_SCROLL_LINES
                                } else {
                                    -MOUSE_SCROLL_LINES
                                };
                                if shell.scrollback_by(delta) {
                                    shell.copy_grid_into(&mut terminal_grid);
                                    renderer.terminal_changed();
                                    terminal_dirty = false;
                                    scene_dirty = true;
                                }
                                selection_anchor = None;
                                selection = None;
                                renderer.set_selection(None);
                                scene_dirty = true;
                            }
                            MouseEventKind::Down(MouseButton::Left) => {
                                let point = mouse_position(mouse.column, mouse.row, &terminal_grid);
                                selection_anchor = Some(point);
                                selection = Some((point, point));
                                renderer.set_selection(selection);
                                scene_dirty = true;
                            }
                            MouseEventKind::Drag(MouseButton::Left)
                            | MouseEventKind::Up(MouseButton::Left) => {
                                if let Some(anchor) = selection_anchor {
                                    let point =
                                        mouse_position(mouse.column, mouse.row, &terminal_grid);
                                    selection = Some((anchor, point));
                                    renderer.set_selection(selection);
                                    scene_dirty = true;
                                }
                                if matches!(mouse.kind, MouseEventKind::Up(_)) {
                                    selection_anchor = None;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Event::FocusGained if !focused => {
                    focused = true;
                    scene_dirty = true;
                    renderer.force_redraw();
                }
                Event::FocusLost if focused => {
                    focused = false;
                    scene_dirty = true;
                    renderer.force_redraw();
                }
                _ => {}
            }
        }

        let now = Instant::now();
        observe_output(
            &shell,
            &mut last_output_bytes,
            &mut burst_until,
            &mut terminal_dirty,
            now,
        );
        expire_notice(&mut status_notice, &mut scene_dirty, &mut renderer, now);
        let frame_due = frame_interval(paused, focused, fps)
            .is_some_and(|interval| now.duration_since(last_frame) >= interval);
        if !frame_due && !scene_dirty && !terminal_dirty {
            continue;
        }
        let dt = now.duration_since(last_frame).as_secs_f32().min(0.25);
        last_frame = now;

        let metrics = reactivity.snapshot();
        theme.set_system_metrics(metrics.cpu_usage, metrics.memory_fraction);
        theme.set_output_burst(now < burst_until);
        if !paused {
            theme.update(dt, metrics.input_rate);
            scene_dirty = false;
        } else if scene_dirty {
            theme.refresh(metrics.input_rate);
            scene_dirty = false;
        }
        if terminal_dirty {
            shell.copy_grid_into(&mut terminal_grid);
            renderer.terminal_changed();
            terminal_dirty = false;
        }
        let notice = status_notice
            .as_ref()
            .filter(|(_, _, deadline)| now < *deadline)
            .map(|(text, accent, _)| (text.as_str(), *accent));
        theme.render(&mut canvas);
        let picker = picker_open.then_some((themes::available(), picker_selection));
        if let Err(error) = renderer.draw(&canvas, &terminal_grid, !paused, notice, picker) {
            if is_terminal_disconnect(&error) {
                terminate.store(true, Ordering::Relaxed);
                break;
            }
            if terminate.load(Ordering::Relaxed) {
                break;
            }
            return Err(error.into());
        }
    }

    let event_result = event_reader.shutdown(terminate.load(Ordering::Relaxed));
    let watchdog_result = terminal_watchdog.shutdown();
    let shell_result = shell.shutdown();
    event_result?;
    watchdog_result?;
    shell_result?;
    Ok(())
}

#[cfg(unix)]
fn terminal_connection_check() -> io::Result<()> {
    let mut size = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let result = unsafe {
        libc::ioctl(
            libc::STDOUT_FILENO,
            libc::TIOCGWINSZ as libc::c_ulong,
            &mut size,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
fn terminal_connection_check() -> io::Result<()> {
    terminal::size().map(|_| ())
}

fn is_terminal_disconnect(error: &io::Error) -> bool {
    if matches!(
        error.kind(),
        io::ErrorKind::BrokenPipe | io::ErrorKind::NotConnected | io::ErrorKind::UnexpectedEof
    ) {
        return true;
    }

    #[cfg(unix)]
    {
        matches!(
            error.raw_os_error(),
            Some(libc::EIO | libc::ENXIO | libc::ENOTTY | libc::EBADF)
        )
    }
    #[cfg(windows)]
    {
        matches!(error.raw_os_error(), Some(6 | 109))
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

fn frame_interval(paused: bool, focused: bool, fps: u16) -> Option<Duration> {
    if paused {
        None
    } else {
        let requested = Duration::from_secs_f64(1.0 / fps as f64);
        Some(if focused {
            requested
        } else {
            requested.max(UNFOCUSED_FRAME_TIME)
        })
    }
}

fn activate_theme(
    theme: &mut Box<dyn Theme>,
    id: &str,
    (width, height): (u16, u16),
    canvas: &mut Canvas,
    renderer: &mut Renderer,
) -> io::Result<(&'static str, Option<String>)> {
    let mut replacement = themes::create(id, width, height).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("theme '{id}' is not registered"),
        )
    })?;
    replacement.resize(width, height);
    let name = replacement.name();
    *theme = replacement;
    let preference_error = crate::config::save_theme(id)
        .err()
        .map(|error| format!("Could not save theme preference: {error}"));
    canvas.clear();
    renderer.force_redraw();
    Ok((name, preference_error))
}

fn theme_notice(name: &str, preference_error: Option<String>) -> String {
    preference_error.unwrap_or_else(|| format!("Theme: {name}"))
}

fn size_for(terminal: &super::pty_shell::TerminalGrid) -> (u16, u16) {
    (terminal.width, terminal.height)
}

fn mouse_position(column: u16, row: u16, terminal: &super::pty_shell::TerminalGrid) -> (u16, u16) {
    (
        column.min(terminal.width.saturating_sub(1)),
        row.min(terminal.height.saturating_sub(1)),
    )
}

fn is_copy_selection_key(key: KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'c'))
        && key
            .modifiers
            .contains(KeyModifiers::CONTROL | KeyModifiers::SHIFT)
}

fn copy_selection_to_terminal(
    terminal: &super::pty_shell::TerminalGrid,
    selection: ((u16, u16), (u16, u16)),
) -> io::Result<()> {
    let text = selected_text(terminal, selection);
    if text.is_empty() {
        return Ok(());
    }
    let encoded = base64_encode(text.as_bytes());
    let mut stdout = io::stdout();
    write!(stdout, "\x1b]52;c;{encoded}\x07")?;
    stdout.flush()
}

fn selected_text(
    terminal: &super::pty_shell::TerminalGrid,
    selection: ((u16, u16), (u16, u16)),
) -> String {
    let (start, end) = selection;
    let (start, end) = if (start.1, start.0) <= (end.1, end.0) {
        (start, end)
    } else {
        (end, start)
    };
    let mut lines = Vec::new();
    for row in start.1..=end.1.min(terminal.height.saturating_sub(1)) {
        let first_column = if row == start.1 { start.0 } else { 0 };
        let last_column = if row == end.1 {
            end.0
        } else {
            terminal.width.saturating_sub(1)
        };
        let mut line = String::new();
        for column in first_column..=last_column.min(terminal.width.saturating_sub(1)) {
            if let Some(cell) = terminal
                .cells
                .get(row as usize * terminal.width as usize + column as usize)
            {
                if !cell.wide_continuation {
                    if let Some(text) = &cell.text {
                        line.push_str(text);
                    } else {
                        line.push(cell.ch);
                    }
                }
            }
        }
        lines.push(line.trim_end_matches(' ').to_string());
    }
    lines.join("\n")
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        output.push(TABLE[(first >> 2) as usize] as char);
        output.push(TABLE[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
        if chunk.len() > 1 {
            output.push(TABLE[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(TABLE[(third & 0x3f) as usize] as char);
        } else {
            output.push('=');
        }
    }
    output
}

fn scrollback_delta(key: KeyEvent, terminal: &super::pty_shell::TerminalGrid) -> Option<i32> {
    if !key.modifiers.contains(KeyModifiers::SHIFT)
        || terminal.alternate_screen
        || terminal.mouse_mode != vt100::MouseProtocolMode::None
    {
        return None;
    }
    let rows = i32::from(terminal.height.saturating_sub(1));
    match key.code {
        KeyCode::PageUp => Some(rows),
        KeyCode::PageDown => Some(-rows),
        _ => None,
    }
}

fn is_alt_char(key: KeyEvent, expected: char) -> bool {
    matches!(key.code, KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&expected))
        && key.modifiers.contains(KeyModifiers::ALT)
        && !key.modifiers.contains(KeyModifiers::CONTROL)
}

fn observe_output(
    shell: &PtyShell,
    last_output_bytes: &mut u64,
    burst_until: &mut Instant,
    terminal_dirty: &mut bool,
    now: Instant,
) {
    let output_bytes = shell.output_bytes();
    let output_delta = output_bytes.saturating_sub(*last_output_bytes);
    if output_delta == 0 {
        return;
    }
    if output_delta > 1024 {
        *burst_until = now + Duration::from_millis(900);
    }
    *last_output_bytes = output_bytes;
    *terminal_dirty = true;
}

fn expire_notice(
    notice: &mut Option<(String, Rgb, Instant)>,
    scene_dirty: &mut bool,
    renderer: &mut Renderer,
    now: Instant,
) {
    if notice
        .as_ref()
        .is_some_and(|(_, _, deadline)| now >= *deadline)
    {
        *notice = None;
        *scene_dirty = true;
        renderer.force_redraw();
    }
}

fn encode_key(key: KeyEvent, application_cursor: bool) -> Result<Vec<u8>, io::Error> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let mut bytes = match key.code {
        KeyCode::Char(ch) if ctrl && ch.is_ascii_alphabetic() => {
            vec![(ch as u8) & 0x1F]
        }

        KeyCode::Char(ch) => {
            let mut buffer = [0; 4];
            ch.encode_utf8(&mut buffer).as_bytes().to_vec()
        }
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Backspace => {
            if ctrl {
                vec![0x17] // Ctrl+W / word erase
            } else {
                vec![0x7f]
            }
        }
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => {
            if ctrl {
                b"\x1b[1;5A".to_vec()
            } else if application_cursor {
                b"\x1bOA".to_vec()
            } else {
                b"\x1b[A".to_vec()
            }
        }
        KeyCode::Down => {
            if ctrl {
                b"\x1b[1;5B".to_vec()
            } else if application_cursor {
                b"\x1bOB".to_vec()
            } else {
                b"\x1b[B".to_vec()
            }
        }
        KeyCode::Right => {
            if ctrl {
                b"\x1b[1;5C".to_vec()
            } else if application_cursor {
                b"\x1bOC".to_vec()
            } else {
                b"\x1b[C".to_vec()
            }
        }
        KeyCode::Left => {
            if ctrl {
                b"\x1b[1;5D".to_vec()
            } else if application_cursor {
                b"\x1bOD".to_vec()
            } else {
                b"\x1b[D".to_vec()
            }
        }
        KeyCode::Home => b"\x1b[H".to_vec(),
        KeyCode::End => b"\x1b[F".to_vec(),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::Insert => b"\x1b[2~".to_vec(),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::F(n @ 1..=4) => format!("\x1bO{}", (b'P' + n - 1) as char).into_bytes(),
        KeyCode::F(n @ 5..=12) => format!("\x1b[{}~", 15 + (n - 5) * 2).into_bytes(),
        _ => return Ok(Vec::new()),
    };
    if alt {
        bytes.insert(0, 0x1b);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rate_depends_on_focus_and_pause_state_not_idle_time() {
        assert_eq!(
            frame_interval(false, true, 30),
            Some(Duration::from_secs_f64(1.0 / 30.0))
        );
        assert_eq!(frame_interval(false, false, 30), Some(UNFOCUSED_FRAME_TIME));
        assert_eq!(
            frame_interval(false, true, 60),
            Some(Duration::from_secs_f64(1.0 / 60.0))
        );
        assert_eq!(frame_interval(true, true, 30), None);
        assert_eq!(frame_interval(true, false, 30), None);
    }

    #[test]
    fn arrow_keys_follow_application_cursor_mode() {
        let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(encode_key(up, false).unwrap(), b"\x1b[A");
        assert_eq!(encode_key(up, true).unwrap(), b"\x1bOA");
        let ctrl_left = KeyEvent::new(KeyCode::Left, KeyModifiers::CONTROL);
        assert_eq!(encode_key(ctrl_left, false).unwrap(), b"\x1b[1;5D");
        let ctrl_right = KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL);
        assert_eq!(encode_key(ctrl_right, false).unwrap(), b"\x1b[1;5C");
    }

    #[test]
    fn shifted_page_keys_scroll_history_only_outside_mouse_driven_screens() {
        let terminal = super::super::pty_shell::TerminalGrid::new(80, 24);
        let page_up = KeyEvent::new(KeyCode::PageUp, KeyModifiers::SHIFT);
        let page_down = KeyEvent::new(KeyCode::PageDown, KeyModifiers::SHIFT);
        assert_eq!(scrollback_delta(page_up, &terminal), Some(23));
        assert_eq!(scrollback_delta(page_down, &terminal), Some(-23));

        let ordinary_page_up = KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE);
        assert_eq!(scrollback_delta(ordinary_page_up, &terminal), None);

        let mut alternate = terminal.clone();
        alternate.alternate_screen = true;
        assert_eq!(scrollback_delta(page_up, &alternate), None);

        let mut mouse_driven = terminal;
        mouse_driven.mouse_mode = vt100::MouseProtocolMode::Press;
        assert_eq!(scrollback_delta(page_up, &mouse_driven), None);
    }

    #[test]
    fn mouse_position_is_clamped_to_terminal_bounds() {
        let terminal = super::super::pty_shell::TerminalGrid::new(80, 24);
        assert_eq!(mouse_position(100, 30, &terminal), (79, 23));
    }

    #[test]
    fn copy_selection_shortcut_and_text_encoding_are_supported() {
        let key = KeyEvent::new(
            KeyCode::Char('C'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        );
        assert!(is_copy_selection_key(key));
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"abc"), "YWJj");
    }

    #[test]
    fn selected_terminal_text_spans_rows_without_trailing_padding() {
        let mut terminal = super::super::pty_shell::TerminalGrid::new(5, 2);
        terminal.cells[1].ch = 'A';
        terminal.cells[2].ch = 'B';
        terminal.cells[5].ch = 'C';
        assert_eq!(selected_text(&terminal, ((1, 0), (0, 1))), "AB\nC");
    }

    #[test]
    fn shifted_tab_and_control_keys_keep_terminal_encodings() {
        let back_tab = KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(encode_key(back_tab, false).unwrap(), b"\x1b[Z");
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(encode_key(ctrl_c, false).unwrap(), [3]);
        let ctrl_d = KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL);
        assert_eq!(encode_key(ctrl_d, false).unwrap(), [4]);
        let ctrl_dot = KeyEvent::new(KeyCode::Char('.'), KeyModifiers::CONTROL);
        assert_eq!(encode_key(ctrl_dot, false).unwrap(), b".");
        for (ch, control_byte) in [('o', 15), ('x', 24), ('g', 7)] {
            let key = KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
            assert_eq!(encode_key(key, false).unwrap(), [control_byte]);
        }
        let tab = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(encode_key(tab, false).unwrap(), b"\t");
        for ch in ['h', 'j', 'k', 'l', 'o'] {
            let key = KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE);
            assert_eq!(encode_key(key, false).unwrap(), ch.to_string().as_bytes());
        }
    }

    #[test]
    fn only_alt_theme_shortcuts_are_intercepted() {
        assert!(is_alt_char(
            KeyEvent::new(KeyCode::Char('T'), KeyModifiers::ALT),
            't'
        ));
        assert!(!is_alt_char(
            KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE),
            't'
        ));
        assert!(!is_alt_char(
            KeyEvent::new(
                KeyCode::Char('t'),
                KeyModifiers::ALT | KeyModifiers::CONTROL
            ),
            't'
        ));
    }

    #[test]
    fn terminal_disconnect_errors_are_classified() {
        assert!(is_terminal_disconnect(&io::Error::new(
            io::ErrorKind::BrokenPipe,
            "terminal closed"
        )));
        #[cfg(unix)]
        {
            assert!(is_terminal_disconnect(&io::Error::from_raw_os_error(
                libc::EIO
            )));
            assert!(!is_terminal_disconnect(&io::Error::from_raw_os_error(
                libc::EACCES
            )));
        }
        #[cfg(windows)]
        assert!(is_terminal_disconnect(&io::Error::from_raw_os_error(6)));
    }
}
