/** A textarea as tall as what is in it. */
export function grow(node: HTMLTextAreaElement, _value?: string) {
  const fit = () => {
    node.style.height = 'auto';
    node.style.height = `${node.scrollHeight + 2}px`;
  };
  fit();
  node.addEventListener('input', fit);
  return { update: fit, destroy: () => node.removeEventListener('input', fit) };
}
