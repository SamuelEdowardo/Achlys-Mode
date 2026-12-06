import { afterEach } from 'vitest';
import { cleanup } from '@testing-library/react';

// Native <dialog>.showModal/close are stubbed in jsdom where top-layer APIs are absent.
if (typeof HTMLDialogElement !== 'undefined') {
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function close() {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
}

afterEach(() => {
  cleanup();
  localStorage.clear();
});
