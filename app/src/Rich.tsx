/** Plain text in which **this** is bold. Help texts stay simple strings, so they can be searched. */
export function Rich({ text }: { text: string }) {
  return text.split("**").map((part, i) => (i % 2 ? <b key={i}>{part}</b> : part));
}

export function Steps({ of }: { of: string[] }) {
  return (
    <ol className="how">
      {of.map((text) => (
        <li key={text}>
          <Rich text={text} />
        </li>
      ))}
    </ol>
  );
}
