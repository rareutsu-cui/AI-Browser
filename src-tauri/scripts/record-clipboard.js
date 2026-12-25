// コピー診断版だけに入る記録用スクリプト。サイトのコピー処理の成否と時間だけを送る。
// 本文、URL、ボタンの文言は読み取っても送らない。戻り値と例外はサイトへそのまま返す。
(function () {
  if (window.__aibClipboardDiag) return;
  Object.defineProperty(window, '__aibClipboardDiag', { value: true });

  var NO_CALL_WAIT_MS = 8000;
  var lastInput = null; // 直近の本物のクリック・キー操作
  var latest = null; // 最後に始まったコピー処理
  var pending = 0;
  var copyClick = null; // 直近の、コピーボタンらしい要素のクリック

  function activation() {
    return navigator.userActivation ? navigator.userActivation.isActive : null;
  }

  function send(record) {
    try {
      window.webkit.messageHandlers.aibClipboard.postMessage(JSON.stringify(record));
    } catch (_) {
      // 記録できなくてもサイトの動作は変えない
    }
  }

  function snapshot() {
    return {
      active: activation(),
      focus: document.hasFocus(),
      visible: document.visibilityState === 'visible',
    };
  }

  function noteInput(event) {
    if (!event.isTrusted) return;
    lastInput = { at: performance.now() };
  }

  function looksLikeCopy(event) {
    var button = event.target && event.target.closest && event.target.closest('button,[role="button"]');
    if (!button) return false;
    var label = ['aria-label', 'data-testid', 'title']
      .map(function (name) { return button.getAttribute(name) || ''; })
      .join(' ') + ' ' + (button.textContent || '').slice(0, 40);
    return /copy|コピー/i.test(label);
  }

  function noteClick(event) {
    if (!event.isTrusted) return;
    noteInput(event);
    if (!looksLikeCopy(event)) return;
    var click = { at: lastInput.at, called: false };
    copyClick = click;
    setTimeout(function () {
      if (!click.called) {
        send({ event: 'noClipboardCall', topFrame: window === window.top, after: snapshot() });
      }
    }, NO_CALL_WAIT_MS);
  }

  window.addEventListener('keydown', noteInput, true);
  window.addEventListener('click', noteClick, true);

  function start(api) {
    var now = performance.now();
    if (copyClick) copyClick.called = true;
    if (pending > 0) latest.overlapped = true;
    pending++;
    latest = {
      event: 'result',
      api: api,
      topFrame: window === window.top,
      overlapped: pending > 1,
      sinceInputMs: lastInput ? Math.round(now - lastInput.at) : null,
      sinceCopyClickMs: copyClick ? Math.round(now - copyClick.at) : null,
      before: snapshot(),
      startedAt: now,
    };
    return latest;
  }

  function finish(record, ok, error) {
    pending--;
    record.ok = ok;
    record.error = ok ? null : String((error && error.name) || 'unknown').slice(0, 40);
    record.durationMs = Math.round(performance.now() - record.startedAt);
    delete record.startedAt;
    record.after = snapshot();
    send(record);
  }

  function wrap(owner, name, api) {
    var original = owner && owner[name];
    if (typeof original !== 'function') return;
    var descriptor = Object.getOwnPropertyDescriptor(owner, name);
    if (!descriptor || !descriptor.configurable) return;
    var wrapped = {
      [name]() {
        var record = start(api);
        var result;
        try {
          result = Reflect.apply(original, this, arguments);
        } catch (error) {
          finish(record, false, error);
          throw error;
        }
        result.then(
          function () { finish(record, true); },
          function (error) { finish(record, false, error); },
        );
        return result;
      },
    }[name];
    Object.defineProperty(owner, name, Object.assign({}, descriptor, { value: wrapped }));
  }

  if (window.Clipboard) {
    wrap(Clipboard.prototype, 'write', 'write');
    wrap(Clipboard.prototype, 'writeText', 'writeText');
  }

  var execDescriptor = Object.getOwnPropertyDescriptor(Document.prototype, 'execCommand');
  if (execDescriptor && execDescriptor.configurable) {
    var originalExec = execDescriptor.value;
    var wrappedExec = {
      execCommand(command) {
        if (String(command).toLowerCase() !== 'copy') {
          return Reflect.apply(originalExec, this, arguments);
        }
        var record = start('execCommand');
        var ok = Reflect.apply(originalExec, this, arguments);
        finish(record, ok, { name: 'returnedFalse' });
        return ok;
      },
    }.execCommand;
    Object.defineProperty(
      Document.prototype,
      'execCommand',
      Object.assign({}, execDescriptor, { value: wrappedExec }),
    );
  }
})();
