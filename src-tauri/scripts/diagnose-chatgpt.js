(function () {
  var editor =
    document.querySelector('main form div.ProseMirror[contenteditable="true"]') ||
    document.querySelector('main #prompt-textarea') ||
    document.querySelector('main textarea[name="prompt"]');
  var scope = (editor && editor.closest('form')) || document.querySelector('main') || document;
  var button =
    scope.querySelector('button[data-testid="send-button"]') ||
    scope.querySelector('#composer-submit-button') ||
    scope.querySelector('button[data-composer-submit]') ||
    scope.querySelector('button[type="submit"]');
  return {
    editorFound: !!editor,
    editorEmpty: !!editor && !String(editor.value || editor.textContent || '').replace(/[\s\u200B\uFEFF]/g, ''),
    sendButtonFound: !!button,
    sendButtonEnabled: !!button && !button.disabled && button.getAttribute('aria-disabled') !== 'true',
  };
})()
