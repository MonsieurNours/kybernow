// Les images du bloc et de la stèle, reliées par Vite : une adresse par nom de docs/plongee.md. Plus d'un
// mégaoctet dans la livraison : seulement pour les pages qui montrent le bloc vivant ($cristal/block).
const found = {
  ...import.meta.glob('../../../brand/v3/produits/plongee/images/*.webp', { eager: true, query: '?url', import: 'default' }),
  ...import.meta.glob('../../../brand/v3/produits/plongee/textures/960/*.webp', { eager: true, query: '?url', import: 'default' }),
  ...import.meta.glob('../../../brand/v3/produits/stele/*.webp', { eager: true, query: '?url', import: 'default' }),
} as Record<string, string>
const byName = new Map(
  Object.entries(found).map(([path, url]) => {
    const file = path.split('/').pop()!.replace(/\.webp$/, '')
    const kind = path.includes('/textures/') ? 'textures' : path.includes('/stele/') ? 'stele' : 'images'
    return [`${kind}/${file}`, url]
  }),
)
/** « textures/g-cle », « images/p-spectre-nuit », « stele/d-rubis-nuit » : ce que demande `BlockView`. */
export const blockUrl = (name: string): string => byName.get(name) ?? ''
