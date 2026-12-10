<html>
<head>
<title>lphant v<%=lphantVersion%></title>
<meta http-equiv="Content-Type" content="text/html; charset=iso-8859-1">
<style type="text/css"> <!-- body { margin-left: 0px; margin-top: 0px; margin-right: 0px; margin-bottom: 0px; font-family: Arial, Helvetica, sans-serif; color: #000000; }
		A.normal {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: #000000; text-decoration:none}
		.normalup {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: red;}
		.normaldown {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: green;}
		.normalme {font-family: Arial, Helvetica, sans-serif;
			font-style: normal;
			font-weight: normal;
			font-size: 11px; 
			color: blue;}
		.ToolBarButtonText { font-family: Arial, Helvetica, sans-serif; font-size: 11px; color: #000000; }
	--> 
	</style>
<script language="JavaScript" type="text/JavaScript">
<!--
function MM_reloadPage(init) {  //reloads the window if Nav4 resized
  if (init==true) with (navigator) {if ((appName=="Netscape")&&(parseInt(appVersion)==4)) {
    document.MM_pgW=innerWidth; document.MM_pgH=innerHeight; onresize=MM_reloadPage; }}
  else if (innerWidth!=document.MM_pgW || innerHeight!=document.MM_pgH) location.reload();
}
MM_reloadPage(true);
function LoadFrame(frameName)
{
	if (frameName=="servers"){
		document.getElementById("srvButton").bgColor="#FFFFFF";
		document.getElementById("downButton").bgColor="";
		document.getElementById("upButton").bgColor="";
		document.getElementById("searchButton").bgColor="";
	}
	else if (frameName=="down"){
		document.getElementById("srvButton").bgColor="";
		document.getElementById("downButton").bgColor="#FFFFFF";
		document.getElementById("upButton").bgColor="";
		document.getElementById("searchButton").bgColor="";
	}
	else if (frameName=="up"){
		document.getElementById("srvButton").bgColor="";
		document.getElementById("downButton").bgColor="";
		document.getElementById("upButton").bgColor="#FFFFFF";
		document.getElementById("searchButton").bgColor="";
	}
	else if (frameName=="search"){
		document.getElementById("srvButton").bgColor="";
		document.getElementById("downButton").bgColor="";
		document.getElementById("upButton").bgColor="";
		document.getElementById("searchButton").bgColor="#FFFFFF";
		var l=location.href;
		var str = l.replace(/main/g,'addlink');
		internal.location="http://www.emugle.com/index.php?burl="+str;
	}
}
//-->
</script>
</head>
<body>
<table height="100%" width="100%"  border="0" cellspacing="0" cellpadding="0">
  
  <tr>
    <td valign="top" bgcolor="#d4d0cb" height=58? defaultBackColor?>
      <table width="100%" bgcolor=#e00058 border="0" cellspacing="0" cellpadding="0">
	  	<tr>
		<td width="401"> 
      		<table width="401" height=58 border="0" cellspacing="0" cellpadding="0" background="ToolBarButtons.gif">
			 <tr>
			  <td width="8">&nbsp;</td>
			  <td id="downButton" width="57" align="center" valign="bottom" class="ToolBarButtonText" bgcolor="#ffffff" ? ToolBarButtonSelectedBackColor?><a href="list.xml" target="internal" onclick="LoadFrame('down')" class="normal"><img src="BtnDownload.gif" width="32" height="32" border=0><br>
				<%=LBL_DOWNLOADS%></a></td>
			  <td id="upButton" width="57" align="center" valign="bottom" class="ToolBarButtonText" sbgcolor="#FF000000" ? ToolBarButtonTextColor?><a href="uploads.asp" target="internal" onclick="LoadFrame('up')" class="normal"><img src="BtnUpload.gif" border=0><br>
				<%=LBL_UPLOADS%></a></td>
			  <td id="searchButton" width="57" align="center" valign="bottom" class="ToolBarButtonText" sbgcolor="#FF000000" ? ToolBarButtonTextColor?><a href="#" onclick="LoadFrame('search')" class="normal"><img src="BtnSearch.gif" width="32" height="32" border=0><br>
				<%=LBL_SEARCH%></a></td>
			  <td  id="srvButton" width="57" align="center" valign="bottom" class="ToolBarButtonText" sbgcolor="#FF000000" ? ToolBarButtonTextColor?> <a href="servers.asp" target="internal" onclick="LoadFrame('servers')" class="normal"><img src="BtnServers.gif" width="32" height="32" border=0><br>
				<%=LBL_SERVERS%></a></td>
			  <!--<td width="57" align="center" valign="bottom" class="ToolBarButtonText" sbgcolor="#FF000000" 'ToolBarButtonTextColor'><img src="BtnFriends.gif" width="32" height="32"><br>
			  <%=LBL_FRIENDS%></td>-->
			  <td width="57" align="center" valign="bottom" class="ToolBarButtonText" sbgcolor="#FF000000" ? ToolBarButtonTextColor?>
			  </td>
			  <td width="54" align="center" valign="middle" class="ToolBarButtonText" sbgcolor="#FF000000" ? ToolBarButtonTextColor?>
				<a href="#" onClick="pref = window.open('preferences.asp','pref','left=20,top=0,width=450,height=600,toolbar=1,resizable=1');pref.focus()">
					<img src="BtnOptions.gif" width="32" height="32" border=0> 
				</a>
			  </td>
			  <td width="54" align="center" valign="middle" class="ToolBarButtonText" sbgcolor="#FF000000" ? ToolBarButtonTextColor?>
				<a href="#" onclick="window.frames[1].location='status.asp?action=connect'">
					 <img src="BtnConnect.gif" width="32" height="32" border=0>
				</a>
			  </td>
			  </tr>
			</table>
		</td>
		<td>
		  <table width="100%" height=58 border="0" cellspacing="0" cellpadding="0">
			  <tr>
			  <td width=315 height=58><img src="ToolBarExtensible.gif" width=315 height="58"></td>
			  <td background="ToolBarExtensible.gif">&nbsp;</td>
			  <td width="7"><img src="ToolBarRight.gif" width=7 height="58"></td>
			</tr>
		  </table>
		</td>
		</tr>
	  </table></td>
  </tr>
  <tr>
  	<td bgcolor="#d4d0cb" height="8"? defaultBackColor?><img name="" src="" width="8" height="1" alt="" style="BACKGROUND-COLOR: #d4d0cb">
	</td>
  </tr>
  <tr>
  	<td height="100%">
      <table width="100%" height="100%" border="0" cellspacing="0" cellpadding="0">
	  	<tr> 
			<td width="8" height="100%"  bgcolor="#d4d0cb" ? defaultBackColor?><img name="" src="" width="8" height="1" alt="" style="BACKGROUND-COLOR: #d4d0cb"></td>
			<td height="100%"><iframe name="internal" id="download_list" style="BORDER-RIGHT:#000000 1px solid; BORDER-TOP:#000000 1px solid; Z-INDEX:1; VISIBILITY:visible; MARGIN:0px; BORDER-LEFT:#000000 1px solid; WIDTH:100%; BORDER-BOTTOM:#000000 1px solid; HEIGHT:100%" src="list.xml"></iframe></td>
			<td width="8" height="100%" bgcolor="#d4d0cb" ? defaultBackColor?><img name="" src="" width="8" height="1" alt="" style="BACKGROUND-COLOR: #d4d0cb"></td>
		</tr>
	  </table>
	</td>
  </tr>
  <tr height="22">
    <td height="22" width="100%">
      <table width="100%" height=22 border="0" cellspacing="0" cellpadding="0">
	  	<tr>
		<td width="771" height=22 bgcolor="#d4d0cb" ? defaultBackColor?>
			<table width="100%" height=22 border="0" cellspacing="0" cellpadding="0" background="StatusBarLeft.gif">
			<tr><td>
			<iframe name="status" id="status" src="status.asp" width="770" height="18" border="0" marginwidth="0" marginheight="0" hspace="0" vspace="0" frameborder="0" scrolling="no" transparency="true" style="FILTER:chroma(color=#FFFFFF)"></iframe>
			</td></tr></table>
		</td>
		<td height=22 bgcolor="#d4d0cb" background="StatusBarExtensible.gif"? defaultBackColor?><img name="" src="" width="1" height="1" alt=""></td>
		<td height=22 width="14" bgcolor="#d4d0cb" ? defaultBackColor?><img src="StatusBarRight.gif" width="14" height="22"></td>
		</tr>
	 </table>
    </td>
  </tr>
</table>
</body>
</html>