# Seat and entity data

The input of the experiment CENTS-E13 of `docs/spec/client-entities.md`. The script of
`../translation-776` runs it.

    MINECRAFT_EULA=true BOT_PORT=25892 ../translation-776/run.sh 26.4 commands.txt OUT

No bot joins. The server summons each vehicle with one passenger, then a marker at each
passenger. The positions are the lines "has the following entity data" of
`OUT/server/server.log`, in the order of `commands.txt`.
