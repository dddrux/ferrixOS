#!/bin/sh
# remove a.zip do indice do git (mantem o arquivo local) e do GitHub no proximo push
git rm --cached --ignore-unmatch a.zip && git add .gitignore && git commit -m "ignora a.zip e remove do repositorio" && git push
# para apagar tambem do historico (opcional): git filter-repo --path a.zip --invert-paths && git push --force
