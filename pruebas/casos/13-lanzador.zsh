source ${0:A:h}/../base.zsh
Z() { $ENTORNO zsh -ic "$1" 2>&1 </dev/null }
es 'auto: estado' "$(Z 'panel auto' | head -1)" 'Inicio automático: sí'
Z 'panel auto no' >/dev/null; [[ -e $CONF/auto-no ]] && bien 'auto no' || mal 'auto no'; Z 'panel auto si' >/dev/null; [[ ! -e $CONF/auto-no ]] && bien 'auto si' || mal 'auto si'
Z 'panel xx' | grep -q Uso: && bien uso || mal uso
F -f /dev/null new-session -d -x 120 -y 40 -s f "env -u TMUX -u TMUX_PANE zsh -i" \; set-option -g status off
fuera() { F capture-pane -p -t f }
sleep .4; F send-keys -t f panel Enter; esperar 6 _en fuera 'F1 shell' && bien 'el comando panel lo abre' || mal 'el comando panel lo abre' "$(fuera)"
P=$(I list-panes -F '#{?@panel,#{pane_id},}' | grep -m1 %); D=$(I list-panes -F '#{?@panel,,#{pane_id}}' | grep -m1 %); libre
litd panel; kd Enter; cumple 'otra vez: salta a él' eval '[[ $(I display-message -p "#{pane_id}") == $P ]]'; es 'sin duplicar' "$(I list-panes | wc -l | tr -d ' ')" 2
k q; cumple cerrado eval '[[ $(I list-panes | wc -l) -eq 1 ]]'; libre; litd panel; kd Enter; esperar 5 _en fuera 'F1 shell' && bien 'se reabre' || mal 'se reabre'
P=$(I list-panes -F '#{?@panel,#{pane_id},}' | grep -m1 %)
F kill-session -t f; esperar 5 eval '! I list-sessions >/dev/null 2>&1' && bien 'cerrar la ventana cierra todo' || mal 'cerrar la ventana cierra todo'
fin
