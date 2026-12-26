function (service) {
  function last(selector) {
    var elements = document.querySelectorAll(selector);
    return elements[elements.length - 1] || null;
  }
  var editor = null;
  var button = null;
  switch (service) {
    case 'GEMINI':
      editor = document.querySelector('main div[contenteditable="true"]');
      button = document.querySelector('button.send-button') ||
        document.querySelector('button[aria-label="プロンプトを送信"]');
      break;
    case 'GROK':
      editor = last('div[contenteditable="true"] p');
      button = last('button[type="submit"]');
      break;
    case 'KIMI':
      editor = document.querySelector('div.chat-input-editor');
      button = document.querySelector('div.send-button-container');
      break;
    case 'DEEPSEEK':
      editor = last('textarea');
      button = last('div[role="button"]');
      break;
    case 'PERPLEXITY':
      editor = last('div[contenteditable="true"] p') || last('textarea[id="ask-input"]');
      button = last('button[aria-label="Submit"], button[aria-label="送信"]');
      break;
    case 'GENSPARK':
      editor = document.querySelector('.search-input') || document.querySelector('textarea[id="searchInput"]');
      button = document.querySelector('div.input-icon') || document.querySelector('div.enter-icon-wrapper');
      break;
    case 'NANI':
      editor = document.querySelector('textarea[data-main-input="true"]') ||
        document.querySelector('textarea[id^="basic-input"]') ||
        last('textarea:not([aria-hidden="true"])');
      if (editor) {
        var parent = editor.parentElement;
        for (var depth = 0; parent && depth < 6 && !button; depth++, parent = parent.parentElement) {
          button = parent.querySelector('button[aria-label="送信"], button[aria-label="Send"]');
        }
      }
      break;
    default:
      throw new Error('Unsupported service');
  }
  var disabled = !!button && (button.disabled ||
    button.getAttribute('aria-disabled') === 'true' ||
    button.classList.contains('disabled'));
  return {
    editorFound: !!editor,
    editorEmpty: !!editor && !String(editor.value || ((editor.closest && editor.closest('[contenteditable="true"]')) || editor).textContent || '').replace(/[\s\u200B\uFEFF]/g, ''),
    sendButtonFound: !!button,
    sendButtonEnabled: !!button && !disabled,
  };
}
