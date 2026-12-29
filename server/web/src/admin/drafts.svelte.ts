// Ce qu'on a tapé dans « Réglages avancés » sans l'enregistrer : changer de page ne le perd pas.
const none = { /** Le nombre qu'on change. */ editing: '' as '' | 'rate' | 'port', number: '', /** Le fichier, et ce qu'il était à la lecture. */ raw: null as string | null, original: '' }
export const drafts = $state({ ...none })
/** On s'en va : le suivant ne trouve rien. */
export const forget = () => void Object.assign(drafts, none)
