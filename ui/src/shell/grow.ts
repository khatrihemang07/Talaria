/** A textarea as tall as what is in it. */
export function grow(node: HTMLTextAreaElement, _value?: string) {
  const resize = () => {
    node.style.height = 'auto';
    node.style.height = `${node.scrollHeight + 2}px`;
  };
  resize();
  node.addEventListener('input', resize);
  return { update: resize, destroy: () => node.removeEventListener('input', resize) };
}
