function dotfiles --description 'Manage the dotfiles repository'
    # This file is a link into the repository, four levels below its root.
    set -l repo (path resolve (status filename) | string replace -r '/home/\.config/fish/functions/[^/]+$' '')
    $repo/dot $argv
end
