export const modelsView = $state({
  filter: '',
  sort: 'name',
  facet: 'all' as 'all' | 'vision' | 'moe' | 'fav',
  engineMode: 'auto' as 'auto' | 'llama_cpp' | 'rusting_strata',
})

export const presetsView = $state({
  filter: '',
})

export const hfView = $state({
  tab: 'search',
  sort: 'downloads',
  dlFilter: 'all' as 'all' | 'active' | 'done' | 'failed',
})

export const backendsView = $state({
  tab: 'local',
  onlyWin: true,
  showAll: false,
})

export const analyticsView = $state({
  period: localStorage.getItem('lll_an_period') || '7d',
  group: localStorage.getItem('lll_an_group') || 'model',
  mode: (localStorage.getItem('lll_an_mode') as 'tokens' | 'groups' | 'speed' | 'cache') || 'tokens',
})
