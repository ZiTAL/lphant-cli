<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.0 Transitional//EN">
<html>
<STYLE>
		TH {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: #000000; 
			background-color: #D4D0CB; 
			border-top: 1px solid #F1EFE2;
			border-right: 1px solid #000000;
			border-bottom: 1px solid #000000;
			border-left: 1px solid #F1EFE2;}
		TD {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: #000000; 
			padding-top: 2px;
			padding-left: 4px;
			padding-right: 4px;
			padding-bottom: 0px;
			nop-text-indent: 5px;}
		TR { background-color: #FFFFFF; }
		.normal {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: #000000;}
		BODY { background-color: #FFFFFF; 
			margin-left: 0px;
			margin-top: 0px;
			margin-right: 0px;
			margin-bottom: 0px;}
</STYLE>
<script language="JavaScript" type="text/javascript">
function changeprio(ip, port, action)
{
	location.href="servers.asp?srv=" + ip + "&pt=" + port + "&action=" + action;
}
</script>

<head>
<title></title>
</head>
<body>
		<table border="0" cellpadding="0" cellspacing="0" ID="Table1">
			<TR>
				<TH noWrap>
					<%=LBL_SERVERNAME%>
				</TH>
				<TH noWrap>
					<%=LBL_ADDRESS%>
				</TH>
				<TH noWrap>
					<%=LBL_FAILED%>
				</TH>
				<TH noWrap>
					<%=LBL_FILES%>
				</TH>
				<TH noWrap>
					<%=LBL_USERS%>
				</TH>
				<TH noWrap>
					<%=LBL_PRIORITY%>
				</TH>
				<TH noWrap>
					&nbsp;
				</TH>
			</TR> 
			<%=<!--srv-->
			<TR>
				<TD noWrap>SEVERNAME</TD>
				<TD noWrap>ADDRESS</TD>
				<TD noWrap>FAILED</TD>
				<TD noWrap>FILES</TD>
				<TD noWrap>USERS</TD>
				<TD noWrap><SELECT class="normal" onchange="changeprio('ID','PORT',this.options[this.selectedIndex].value )" name="prsel" ID="S2">
						<OPTION value="prlo" SELLO>Low</OPTION>
						<OPTION value="prno" SELNO>Normal</OPTION>
						<OPTION value="prhi" SELHI>High</OPTION>
					</SELECT></TD>
				<TD noWrap><a href="servers.asp?srv=ID&pt=PORT&action=connect">Connect</a> <a href="servers.asp?srv=ID&pt=PORT&action=delete">Delete</a></TD>
			</TR> %>
		</table>
		<form action="servers.asp" method="get" >
		  IP:
		  <input name="addip" type="text" id="addip" size="15" maxlength="15">
	<%=LBL_PORT%>:	
	<input name="addport" type="text" id="addport" size="4" maxlength="4">
    <input type="submit" name="Submit" value="<%=LBL_ACCEPT%>">
    <br>
    <%=LBL_DOWNLOAD_SERVERLIST%>: 
    <input name="srvlist" type="text" id="srvlist">
    <input type="submit" name="Submit2" value="<%=LBL_ACCEPT%>">        
                        </form>		
</body>
</html>
