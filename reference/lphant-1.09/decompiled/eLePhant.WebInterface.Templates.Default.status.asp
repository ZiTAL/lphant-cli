<html><head><meta http-equiv="Refresh" content="20;URL=status.asp"/>
<style>
		TD {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: #000000;} 
</style>
</head>
<body>
<table width="100%" height=18 border="0" cellspacing="0" cellpadding="0"><tr>
<td valign=top width="342" valign="middle"><DIV STYLE="margin-left: 4px; hidden;text-overflow:ellipsis;height:14;width:335"><%=lastLogMessage%></DIV></td>
<td valign=top width="200"><font color=Red size=2><%=LBL_UP%><%=speedup%></font> <font color=Green size=2><%=LBL_DO%><%=speeddown%></font> <font color=Blue size=2><%=LBL_AVGDO%><%=speedavgdown%></font></td>
<td valign=top><span title="ID:<%=myid%> <%=LBL_FILES%>:<%=serverfiles%> <%=LBL_USERS%>:<%=serverusers%>"><DIV STYLE="overflow: hidden;text-overflow:ellipsis"><%=serverstatus%></DIV></span></td>
</tr></table></body></html>
