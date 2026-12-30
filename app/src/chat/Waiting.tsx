import { useState } from 'react';
import type { Later, Said } from '../core/types';

interface Props {
  later: Later;
  running: boolean;
  /** The agent that goes on after this one, as the user knows it. */
  next?: string;
  /** Other words, or none to take it away; `now` for the work that goes on, or at once if none does. */
  onChange: (said: string, text: string | null, now: boolean) => Promise<unknown>;
  /** Absent where the agent cannot be changed. */
  onSwitchNow?: () => void;
  onKeepAgent?: () => void;
}

function Line({ said, running, onChange }: { said: Said; running: boolean; onChange: Props['onChange'] }) {
  const [text, setText] = useState<string | null>(null);
  const more = [said.pictures && `${said.pictures} picture${said.pictures > 1 ? 's' : ''}`, ...said.files].filter(Boolean).join(', ');
  if (text !== null)
    return (
      <li>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void onChange(said.id, text, said.now && running);
            setText(null);
          }}
        >
          <textarea aria-label="Change this message" autoFocus rows={2} value={text} onChange={(e) => setText(e.target.value)} />
          <button className="primary" disabled={!text.trim() && !more}>
            Save
          </button>
          <button type="button" onClick={() => setText(null)}>
            Cancel
          </button>
        </form>
      </li>
    );
  return (
    <li>
      <span className="words">
        {said.text || more}
        {said.text && more && <small> {more}</small>}
      </span>
      <small>{!running || said.held ? 'Not sent' : said.now ? 'At its next step' : 'When it is done'}</small>
      {!(running && said.now) && (
        <button type="button" onClick={() => void onChange(said.id, said.text, true)}>
          {running ? 'Tell it now' : 'Send'}
        </button>
      )}
      <button type="button" className="ghost" onClick={() => setText(said.text)}>
        Edit
      </button>
      <button type="button" className="ghost" aria-label="Take this message back" title="Take it back" onClick={() => void onChange(said.id, null, false)}>
        ×
      </button>
    </li>
  );
}

/** What the user said or chose while the agent works, until it has happened. */
export function Waiting({ later, running, next, onChange, onSwitchNow, onKeepAgent }: Props) {
  if (!later.said.length && !next) return null;
  return (
    <ul className="later" aria-label="Waits its turn">
      {next && (
        <li>
          <span className="words">
            <b>{next}</b> takes over when this is done
          </span>
          {onSwitchNow && (
            <button type="button" title="Stops the one at work; the other goes on from there" onClick={onSwitchNow}>
              Take over now
            </button>
          )}
          {onKeepAgent && (
            <button type="button" className="ghost" onClick={onKeepAgent}>
              Do not change
            </button>
          )}
        </li>
      )}
      {later.said.map((said) => (
        <Line key={said.id} said={said} running={running} onChange={onChange} />
      ))}
    </ul>
  );
}
