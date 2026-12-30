import { useState } from 'react';

/** A word to one that works, beside its card. */
export function Aside({ label, placeholder, button, onSay, onClose }: { label: string; placeholder: string; button: string; /** whether it was said: if not, the words stay */ onSay: (text: string) => Promise<boolean>; onClose: () => void }) {
  const [text, setText] = useState('');
  return (
    <form
      className="aside"
      onSubmit={(e) => {
        e.preventDefault();
        if (!text.trim()) return;
        void onSay(text.trim()).then((said) => said && onClose());
      }}
    >
      <input aria-label={label} autoFocus value={text} placeholder={placeholder} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && onClose()} />
      <button className="primary" disabled={!text.trim()}>
        {button}
      </button>
      <button type="button" onClick={onClose}>
        Cancel
      </button>
    </form>
  );
}
