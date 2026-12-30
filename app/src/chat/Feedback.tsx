import { useState } from 'react';

const OFTEN = ['Too long', 'Too short', 'Not what I asked', 'Something is wrong', 'Something is missing', 'Simpler words'];

interface Props {
  agent: string;
  /** Goes to the agent, which does it again. */
  onTell: (text: string) => Promise<boolean>;
  /** Kept as a lesson, to be tested. */
  onRemember: (lesson: string) => Promise<boolean>;
}

/** What the user thinks of an answer: a press or two, and their own words if they like. */
export function Feedback({ agent, onTell, onRemember }: Props) {
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);
  const [words, setWords] = useState('');
  const [keep, setKeep] = useState(false);
  const [busy, setBusy] = useState(false);
  const text = [picked.join('. '), words.trim()].filter(Boolean).join('. ');
  if (!open)
    return (
      <button type="button" className="ghost read" onClick={() => setOpen(true)}>
        Feedback
      </button>
    );
  return (
    <form
      className="feedback"
      aria-label="Your feedback"
      onSubmit={async (e) => {
        e.preventDefault();
        setBusy(true);
        // the lesson first: an answer that is written again closes this
        const kept = !keep || (await onRemember(text));
        if (kept && (await onTell(`About your last answer: ${text}. Please do it again with this in mind.`))) setOpen(false);
        setBusy(false);
      }}
    >
      <div className="chips">
        {OFTEN.map((what) => (
          <button
            key={what}
            type="button"
            aria-pressed={picked.includes(what)}
            onClick={() => setPicked((old) => (old.includes(what) ? old.filter((o) => o !== what) : [...old, what]))}
          >
            {what}
          </button>
        ))}
      </div>
      <input aria-label="In your own words" value={words} placeholder="In your own words, if you like" onChange={(e) => setWords(e.target.value)} />
      <footer>
        <label title="It waits under Team, Improve, where you test it before it is kept">
          <input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} /> Also teach {agent} this for next time
        </label>
        <button type="button" onClick={() => setOpen(false)}>
          Cancel
        </button>
        <button className="primary" disabled={!text || busy}>
          Tell it
        </button>
      </footer>
    </form>
  );
}
