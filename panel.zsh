# Panel izquierdo de Terminal. Lo carga ~/.zshrc.
#   panel            abre el panel (o salta a él)
#   panel auto no    deja de abrirse solo en las ventanas nuevas
#   panel auto si    vuelve a abrirse solo
# Para saltarlo una vez: PANEL_NO=1

panel() {
  local dir=~/.config/panel
  if [[ $1 == auto ]]; then
    case ${2:l} in
      no) : >| $dir/auto-no && print 'El panel ya no se abrirá solo. Para volver: panel auto si' ;;
      si|sí) rm -f $dir/auto-no && print 'El panel se abrirá solo en las ventanas nuevas.' ;;
      *) [[ -e $dir/auto-no ]] && print 'Inicio automático: no' || print 'Inicio automático: sí'
         print 'Uso: panel auto si | panel auto no' ;;
    esac
    return
  elif [[ -n $1 ]]; then
    print -u2 'Uso: panel | panel auto si | panel auto no'; return 1
  fi
  if ! command -v tmux >/dev/null; then print -u2 'Falta tmux.'; return 1; fi
  if [[ ! -x $dir/panel ]]; then print -u2 "Falta el programa $dir/panel. Vuelve a instalarlo con instalar.sh"; return 1; fi
  local -a lado=(split-window -hbf -l 34 -c "$PWD" "exec ${(q)dir}/panel")
  if [[ $TMUX == */panel,* ]]; then
    local id=$(tmux list-panes -F '#{?@panel,#{pane_id},}' | grep -m1 %)
    if [[ -n $id ]]; then tmux select-pane -t $id; else tmux $lado; fi
    return
  elif [[ -n $TMUX ]]; then
    print -u2 'Ya estás dentro de otro tmux.'; return 1
  fi
  lado[1]=(split-window -d)  # al abrir, se escribe en la shell de la derecha
  tmux -L panel -f $dir/tmux.conf new-session -c "$PWD" \; $lado
}

if [[ $TMUX == */panel,* ]]; then
  # Avisan al panel de si esta shell está libre o ejecutando algo.
  _panel_libre() { tmux set-option -p -t $TMUX_PANE @libre 1 2>/dev/null }
  _panel_ocupada() { tmux set-option -p -t $TMUX_PANE @libre 0 2>/dev/null }
  autoload -Uz add-zsh-hook
  add-zsh-hook precmd _panel_libre
  add-zsh-hook preexec _panel_ocupada
  # Aparta lo que haya a medio escribir; vuelve en la línea siguiente.
  _panel_apartar() { zle push-input }
  zle -N _panel_apartar
  bindkey '\e[990~' _panel_apartar

elif [[ -o interactive && -t 0 && -t 1 && $TERM_PROGRAM == Apple_Terminal && -z $TMUX$SSH_CONNECTION$SSH_TTY
        && -z $PANEL_NO && -z $ZSH_EXECUTION_STRING && ! -e ~/.config/panel/auto-no ]] &&
     { [[ -o login && $SHLVL == 1 ]] || [[ -n $_PANEL_ESPERA ]] }; then
  # Se abre una sola vez, antes del primer mensaje de la shell. Al salir queda esta shell normal.
  unset _PANEL_ESPERA
  autoload -Uz add-zsh-hook
  _panel_auto() {
    add-zsh-hook -d precmd _panel_auto
    (( COLUMNS >= 70 && LINES >= 12 )) || return 0
    command -v tmux >/dev/null && [[ -r ~/.config/panel/tmux.conf ]] || return 0
    # Si Terminal ya ha escrito un comando (.command, do script...), se ejecuta sin panel.
    if zmodload zsh/zselect 2>/dev/null && zselect -t 10 -r 0; then
      add-zsh-hook preexec _panel_primero
      return 0
    fi
    panel || print -u2 'El panel no se pudo abrir. Esta es una shell normal.'
    return 0
  }
  # Los perfiles derivados de "Pro" escriben `zsh` al abrirse: el panel se abre en esa segunda shell.
  _panel_primero() {
    add-zsh-hook -d preexec _panel_primero
    if [[ $1 == zsh ]]; then
      export _PANEL_ESPERA=1
      _panel_soltar() { unset _PANEL_ESPERA; add-zsh-hook -d precmd _panel_soltar }
      add-zsh-hook precmd _panel_soltar
    fi
  }
  add-zsh-hook precmd _panel_auto
fi
