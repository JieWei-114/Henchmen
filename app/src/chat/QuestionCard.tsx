import { useState } from 'react';
import type { Item } from '../core/types';

/** An agent asks the user: one press, or their own words. */
export function QuestionCard({ item, onAnswer }: { item: Item; onAnswer: (approval: string, text: string) => Promise<unknown> }) {
  const [own, setOwn] = useState('');
  const [sending, setSending] = useState(false);
  const { tool, choices = [] } = item;
  if (!tool) return null;
  const { approval } = tool;
  if (!approval)
    return (
      <div className="question over">
        <p>{tool.target}</p>
        <p className="said">{tool.status === 'done' ? <b>{tool.output}</b> : (tool.output ?? 'Not answered')}</p>
      </div>
    );
  const answer = async (text: string) => {
    if (!text.trim() || sending) return;
    setSending(true);
    // when it went, the card is drawn anew without its buttons
    await onAnswer(approval, text);
    setSending(false);
  };
  return (
    <section className="question" aria-label="A question for you">
      <p>{tool.target}</p>
      {choices.length > 0 && (
        <div className="choices">
          {choices.map((c) => (
            <button key={c.label} type="button" disabled={sending} onClick={() => void answer(c.label)}>
              <b>{c.label}</b>
              {c.about && <small>{c.about}</small>}
            </button>
          ))}
        </div>
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void answer(own);
        }}
      >
        <input aria-label="Your own answer" value={own} placeholder={choices.length ? 'Or say it your way' : 'Your answer'} onChange={(e) => setOwn(e.target.value)} />
        {own.trim() ? (
          <button className="primary" disabled={sending}>
            Answer
          </button>
        ) : (
          <button type="button" disabled={sending} onClick={() => void answer('You decide. Say in your answer what you chose and why.')}>
            You decide
          </button>
        )}
      </form>
    </section>
  );
}
