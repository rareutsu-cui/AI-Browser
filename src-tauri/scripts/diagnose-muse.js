(function () {
  var editor =
    document.querySelector('[data-hatch-composer-chrome] textarea') ||
    document.querySelector('textarea[data-hatch-composer-prehydration-input]');
  var scope = (editor && editor.closest('[data-hatch-composer-chrome]')) || document;
  var button =
    scope.querySelector('button[data-pel-click="chat_send_message"]') ||
    scope.querySelector('button[aria-label="送信"], button[aria-label="Send"]');
  return {
    editorFound: !!editor,
    editorEmpty: !!editor && !String(editor.value || '').replace(/[\s\u200B\uFEFF]/g, ''),
    sendButtonFound: !!button,
    sendButtonEnabled: !!button && !button.disabled && button.getAttribute('aria-disabled') !== 'true',
  };
})()
