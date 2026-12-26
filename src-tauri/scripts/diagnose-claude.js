(function () {
  var paragraphs = document.querySelectorAll('div[contenteditable="true"] p');
  var editor = paragraphs[paragraphs.length - 1];
  var button =
    document.querySelector('button[data-testid="chat-input-send"]') ||
    document.querySelector('button[aria-label="メッセージを送信"]') ||
    document.querySelector('button[aria-label="Send message"]');
  if (!button) {
    var closed = Array.from(document.querySelectorAll('div[data-state="closed"]'))
      .filter(function (el) { return el.getAttributeNames().length === 1; });
    var inMain = closed.filter(function (el) { return !!el.closest('main'); });
    var candidates = inMain.length ? inMain : closed;
    var last = candidates[candidates.length - 1];
    var buttons = last ? last.querySelectorAll('button') : [];
    button = buttons[buttons.length - 1];
  }
  return {
    editorFound: !!editor,
    editorEmpty: !!editor && !String(((editor.closest && editor.closest('[contenteditable="true"]')) || editor).textContent || '').replace(/[\s\u200B\uFEFF]/g, ''),
    sendButtonFound: !!button,
    sendButtonEnabled: !!button && !button.disabled && button.getAttribute('aria-disabled') !== 'true',
  };
})()
